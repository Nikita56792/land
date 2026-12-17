//! Extract Parhelio's NUSPacker WUP releases directly from the downloaded ZIP.
use aes::cipher::{BlockDecryptMut, KeyIvInit};
use anyhow::{bail, ensure, Context, Result};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use zip::ZipArchive;

// Public NUSPacker Settings.defaultEncryptionKey for homebrew content.
// No ticket decryption, Wii U common key or console-specific data is needed.
const CONTENT_KEY: &[u8; 16] = b"\x13\x37\x13\x37\x13\x37\x13\x37\x13\x37\x13\x37\x13\x37\x13\x37";
const BLOCK: usize = 0x10000;
const HASH_HEADER: usize = 0x400;
type AesCbc = cbc::Decryptor<aes::Aes128>;

fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes(data[offset..offset + 4].try_into().unwrap())
}

fn check_cancel(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        bail!("Установка отменена (cancelled)");
    }
    Ok(())
}

fn read_small(zip: &mut ZipArchive<File>, name: &str, max: usize) -> Result<Vec<u8>> {
    let entry = zip.by_name(name).with_context(|| format!("WUP: {name}"))?;
    let mut bytes = vec![];
    entry.take(max as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(!bytes.is_empty() && bytes.len() <= max, "WUP: {name}");
    Ok(bytes)
}

struct Content {
    id: u32,
    index: u16,
    hashed: bool,
    size: u64,
    digest: [u8; 20],
}

fn contents(tmd: &[u8], title_id: &str) -> Result<Vec<Content>> {
    ensure!(tmd.len() >= 0xb04, "WUP: отсутствует таблица TMD");
    ensure!(
        hex::encode(&tmd[0x18c..0x194]).eq_ignore_ascii_case(title_id),
        "WUP: Title ID отличается от каталога"
    );
    let count = u16::from_be_bytes([tmd[0x1de], tmd[0x1df]]) as usize;
    let records = tmd
        .get(0xb04..0xb04 + count * 48)
        .context("WUP: неполная TMD")?;
    let info = &tmd[0x204..0xb04];
    ensure!(
        count > 0 && Sha256::digest(info)[..] == tmd[0x1e4..0x204],
        "WUP: повреждена TMD"
    );
    let mut verified = 0;
    for group in info.as_chunks::<36>().0 {
        let start = u16::from_be_bytes([group[0], group[1]]) as usize;
        let len = u16::from_be_bytes([group[2], group[3]]) as usize;
        if len == 0 {
            continue;
        }
        ensure!(
            start == verified && start + len <= count,
            "WUP: диапазон TMD"
        );
        let digest = Sha256::digest(&records[start * 48..(start + len) * 48]);
        ensure!(digest[..] == group[4..], "WUP: контрольная сумма TMD");
        verified += len;
    }
    ensure!(verified == count, "WUP: пропущены записи TMD");
    let mut entries = Vec::with_capacity(count);
    for row in records.as_chunks::<48>().0 {
        let index = u16::from_be_bytes([row[4], row[5]]);
        let size = u64::from_be_bytes(row[8..16].try_into()?);
        let hashed = row[7] & 2 != 0;
        ensure!(
            index as usize == entries.len()
                && size > 0
                && size <= u32::MAX as u64
                && size % (if hashed { BLOCK as u64 } else { 16 }) == 0,
            "WUP: неподдерживаемая таблица данных"
        );
        entries.push(Content {
            id: u32_at(row, 0),
            index,
            hashed,
            size,
            digest: row[16..36].try_into()?,
        });
    }
    Ok(entries)
}

fn decrypt(cipher: &mut AesCbc, bytes: &mut [u8]) {
    for chunk in bytes.as_chunks_mut::<16>().0 {
        cipher.decrypt_block_mut(chunk.into());
    }
}

fn hashed_block<'a>(block: &'a mut [u8], n: usize, h3: &[u8]) -> Result<&'a [u8]> {
    let (hashes, data) = block.split_at_mut(HASH_HEADER);
    decrypt(
        &mut AesCbc::new(CONTENT_KEY.into(), &Default::default()),
        hashes,
    );
    let h0 = n % 16 * 20;
    let h1 = 0x140 + n / 16 % 16 * 20;
    let h2 = 0x280 + n / 256 % 16 * 20;
    let root = n / 4096 * 20;
    let data_iv = (&hashes[h0..h0 + 16]).into();
    decrypt(&mut AesCbc::new(CONTENT_KEY.into(), data_iv), data);
    ensure!(
        Sha1::digest(&*data)[..] == hashes[h0..h0 + 20]
            && Sha1::digest(&hashes[..0x140])[..] == hashes[h1..h1 + 20]
            && Sha1::digest(&hashes[0x140..0x280])[..] == hashes[h2..h2 + 20]
            && Sha1::digest(&hashes[0x280..0x3c0])[..] == h3[root..root + 20],
        "WUP: не совпали хеши блока {n}"
    );
    Ok(data)
}

fn decode(
    zip: &mut ZipArchive<File>,
    prefix: &str,
    part: &Content,
    cancel: &AtomicBool,
    mut output: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    let upper = format!("{prefix}{:08X}", part.id);
    let stem = if zip.index_for_name(&format!("{upper}.app")).is_some() {
        upper
    } else {
        format!("{prefix}{:08x}", part.id)
    };
    let mut iv = [0; 16];
    iv[..2].copy_from_slice(&part.index.to_be_bytes());
    let mut cipher = AesCbc::new(CONTENT_KEY.into(), (&iv).into());
    let mut sha = Sha1::new();
    let mut h3 = vec![];
    if part.hashed {
        let size = (part.size / BLOCK as u64).div_ceil(4096) as usize * 20;
        h3 = read_small(zip, &format!("{stem}.h3"), size)?;
        ensure!(
            h3.len() == size && Sha1::digest(&h3)[..] == part.digest,
            "WUP: повреждён {stem}.h3"
        );
    }
    let mut entry = zip.by_name(&format!("{stem}.app"))?;
    ensure!(
        entry.size() == part.size,
        "WUP: размер {stem}.app отличается от TMD"
    );
    let mut buf = vec![0; BLOCK];
    let mut remaining = part.size;
    let mut n = 0;
    while remaining > 0 {
        check_cancel(cancel)?;
        let len = remaining.min(BLOCK as u64) as usize;
        let block = &mut buf[..len];
        entry.read_exact(block)?;
        if part.hashed {
            output(hashed_block(block, n, &h3)?)?;
        } else {
            decrypt(&mut cipher, block);
            sha.update(&*block);
            output(block)?;
        }
        remaining -= len as u64;
        n += 1;
    }
    ensure!(entry.read(&mut buf)? == 0, "WUP: лишние данные");
    ensure!(
        part.hashed || sha.finalize()[..] == part.digest,
        "WUP: повреждён {stem}.app или сборка использует другой ключ NUSPacker"
    );
    Ok(())
}

#[derive(Debug)]
struct GameFile {
    path: PathBuf,
    offset: u64,
    len: u64,
}

fn parse_fst(fst: &[u8], parts: &[Content]) -> Result<Vec<Vec<GameFile>>> {
    ensure!(
        fst.len() >= 32
            && &fst[..4] == b"FST\0"
            && u32_at(fst, 4) == 32
            && u32_at(fst, 8) as usize == parts.len(),
        "WUP: неверный заголовок FST"
    );
    let base = 32 + parts.len() * 32;
    ensure!(
        base + 16 <= fst.len(),
        "WUP: отсутствует корневая папка FST"
    );
    let count = u32_at(fst, base + 8) as usize;
    ensure!(
        (1..=200_000).contains(&count) && base + count * 16 <= fst.len(),
        "WUP: размер FST"
    );
    let strings = &fst[base + count * 16..];
    let mut stack = vec![(count, PathBuf::new())];
    let mut files: Vec<Vec<GameFile>> = (0..parts.len()).map(|_| vec![]).collect();
    for i in 1..count {
        while i >= stack.last().unwrap().0 {
            stack.pop();
        }
        let row = &fst[base + i * 16..][..16];
        let tail = strings
            .get((u32_at(row, 0) & 0xffffff) as usize..)
            .context("FST: имя")?;
        let end = tail
            .iter()
            .take(256)
            .position(|b| *b == 0)
            .context("FST: длина имени")?;
        let name = std::str::from_utf8(&tail[..end])?;
        ensure!(
            !name.is_empty()
                && !name.contains(['/', '\\', ':'])
                && !name.ends_with(['.', ' '])
                && !name.chars().any(char::is_control),
            "FST: недопустимое имя файла"
        );
        let (limit, dir) = stack.last().unwrap();
        let path = dir.join(name);
        let length = u32_at(row, 8);
        if row[0] == 1 {
            ensure!(
                length as usize > i && length as usize <= *limit && stack.len() < 64,
                "FST: границы папки"
            );
            stack.push((length as usize, path));
        } else {
            let idx = u16::from_be_bytes([row[14], row[15]]) as usize;
            ensure!(
                row[0] == 0 && idx > 0 && idx < parts.len(),
                "FST: неверный индекс файла"
            );
            let offset = u32_at(row, 4) as u64 * 32;
            let len = length as u64;
            ensure!(
                offset + len <= parts[idx].size,
                "FST: файл выходит за границы блока"
            );
            files[idx].push(GameFile { path, offset, len });
        }
    }
    for list in &mut files {
        list.sort_by_key(|file| (file.offset, file.len));
    }
    Ok(files)
}

// Write sorted FST ranges in one pass so even the largest .app only needs
// one 64 KiB buffer and no intermediate decrypted copy on disk.
struct Output<'a> {
    root: &'a Path,
    files: &'a [GameFile],
    current: Option<File>,
    pos: u64,
}

impl Output<'_> {
    fn write(&mut self, data: &[u8]) -> Result<()> {
        let end = self.pos + data.len() as u64;
        while let Some(file) = self.files.first() {
            if file.offset > end {
                break;
            }
            if self.current.is_none() {
                ensure!(file.offset >= self.pos, "FST: перекрывающиеся файлы");
                let path = self.root.join(&file.path);
                fs::create_dir_all(path.parent().unwrap())?;
                self.current = Some(
                    File::create_new(&path)
                        .with_context(|| format!("Не удалось создать файл {}", file.path.display()))?,
                );
            }
            let start = file.offset.saturating_sub(self.pos) as usize;
            let stop = (file.offset + file.len).min(end);
            self.current
                .as_mut()
                .unwrap()
                .write_all(&data[start..(stop - self.pos) as usize])?;
            if stop < file.offset + file.len {
                break;
            }
            if let Some(done_file) = self.current.take() {
                done_file.sync_all()?;
            }
            self.files = &self.files[1..];
        }
        self.pos = end;
        Ok(())
    }
}

pub fn prepare(
    archive: &Path,
    destination: &Path,
    title_id: &str,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, u64, &str),
) -> Result<(PathBuf, u64, usize)> {
    check_cancel(cancel)?;
    ensure!(
        !destination.try_exists()?,
        "Папка игры уже существует. Выберите другую папку или переместите прежнюю копию."
    );
    let parent = destination.parent().context("Не указана папка назначения")?;
    let mut zip = ZipArchive::new(File::open(archive)?)?;
    let mut prefixes = zip
        .file_names()
        .filter_map(|s| s.strip_suffix("title.tmd"))
        .filter(|p| p.is_empty() || p.ends_with('/'));
    let prefix = prefixes.next().context("WUP: нет title.tmd")?.to_owned();
    ensure!(prefixes.next().is_none(), "WUP: несколько игр в архиве");
    drop(prefixes);
    let tmd = read_small(&mut zip, &format!("{prefix}title.tmd"), 4 * 1024 * 1024)?;
    let parts = contents(&tmd, title_id)?;
    let total: u64 = parts.iter().map(|p| p.size).sum();
    ensure!(
        total <= archive.metadata()?.len().saturating_mul(4) && parts[0].size <= 32 * 1024 * 1024,
        "WUP: недопустимый размер содержимого"
    );
    if let Some(free) = crate::drives::available_space_for_path(parent) {
        ensure!(
            free >= total + 32 * 1024 * 1024,
            "Недостаточно места для расшифровки содержимого"
        );
    }
    let mut fst = Vec::new();
    decode(&mut zip, &prefix, &parts[0], cancel, |bytes| {
        fst.extend_from_slice(bytes);
        Ok(())
    })?;
    let files = parse_fst(&fst, &parts)?;
    let stage = tempfile::Builder::new()
        .prefix(".parhelio-decrypt-")
        .tempdir_in(parent)?;
    let mut written = 0;
    let mut file_count = 0;
    let mut done = parts[0].size;
    for (part, list) in parts.iter().zip(&files).skip(1) {
        let mut output = Output {
            root: stage.path(),
            files: list,
            current: None,
            pos: 0,
        };
        let name = format!("{:08x}.app", part.id);
        decode(&mut zip, &prefix, part, cancel, |bytes| {
            output.write(bytes)?;
            done += if part.hashed {
                BLOCK as u64
            } else {
                bytes.len() as u64
            };
            progress(done, total, &name);
            Ok(())
        })?;
        ensure!(output.files.is_empty(), "FST: неполный файл в {name}");
        written += list.iter().map(|f| f.len).sum::<u64>();
        file_count += list.len();
    }
    let root = stage.path();
    ensure!(
        root.join("meta/meta.xml").is_file()
            && root.join("code/app.xml").is_file()
            && root.join("content").is_dir()
            && fs::read_dir(root.join("code"))?.flatten().any(|e| {
                let p = e.path();
                p.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("rpx"))
                    && p.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
            }),
        "В пакете WUP отсутствуют файлы игры"
    );
    check_cancel(cancel)?;
    ensure!(
        !destination.try_exists()?,
        "Папка назначения уже занята"
    );
    fs::rename(root, destination).context("Не удалось сохранить папку игры")?;
    Ok((destination.to_owned(), written, file_count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_corrupt_content_even_with_valid_zip_crc() -> Result<()> {
        let file = tempfile::NamedTempFile::new()?;
        let mut zip = zip::ZipWriter::new(file.reopen()?);
        zip.start_file("00000001.app", zip::write::SimpleFileOptions::default())?;
        zip.write_all(&[0; 16])?;
        zip.finish()?;
        let mut archive = ZipArchive::new(file.reopen()?)?;
        let part = Content {
            id: 1,
            index: 1,
            hashed: false,
            size: 16,
            digest: [0; 20],
        };
        let err = decode(&mut archive, "", &part, &AtomicBool::new(false), |_| Ok(())).unwrap_err();
        assert!(err.to_string().contains("00000001.app"));
        assert!(hashed_block(&mut vec![0; BLOCK], 0, &[0; 20]).is_err());
        Ok(())
    }

    #[test]
    fn rejects_escape_and_truncated_fst() {
        let mut fst = vec![0u8; 128];
        fst[..4].copy_from_slice(b"FST\0");
        fst[7] = 32;
        fst[11] = 1;
        fst[75] = 2;
        fst[80] = 1;
        fst[91] = 2;
        fst[96..98].copy_from_slice(b"..");
        let parts = [Content {
            id: 0,
            index: 0,
            hashed: false,
            size: 128,
            digest: [0; 20],
        }];
        assert!(parse_fst(&fst, &parts).is_err());
        assert!(parse_fst(&fst[..90], &parts).is_err());
        fst[96..98].copy_from_slice(b"ok");
        assert!(parse_fst(&fst, &parts).is_ok());
    }

    #[test]
    #[ignore = "requires staged WUP releases and an empty WUP_TEST_DIR"]
    fn staged_releases() -> Result<()> {
        let root = PathBuf::from(std::env::var("WUP_TEST_DIR")?);
        let archives = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../downloads/staged-zips");
        for game in crate::catalog::embedded_catalog().unwrap().games {
            for pkg in game.packages.iter().filter(|p| p.format == "wup") {
                let archive = archives.join(&pkg.file_name);
                let destination = root.join(&game.slug);
                let cancel = AtomicBool::new(false);
                assert!(prepare(
                    &archive,
                    &destination,
                    "0000000000000000",
                    &cancel,
                    |_, _, _| {}
                )
                .is_err());
                let interrupted = prepare(
                    &archive,
                    &destination,
                    &game.title_id,
                    &cancel,
                    |_, _, _| cancel.store(true, Ordering::Relaxed),
                );
                assert!(interrupted.unwrap_err().to_string().contains("cancelled"));
                assert!(!destination.exists());
                cancel.store(false, Ordering::Relaxed);
                let mut finished = false;
                let result = prepare(
                    &archive,
                    &destination,
                    &game.title_id,
                    &cancel,
                    |done, total, _| finished = done == total,
                )?;
                assert!(finished && result.1 > 0 && result.2 > 0);
                assert!(prepare(
                    &archive,
                    &destination,
                    &game.title_id,
                    &cancel,
                    |_, _, _| {}
                )
                .is_err());
                println!("{result:?}");
            }
        }
        Ok(())
    }
}
