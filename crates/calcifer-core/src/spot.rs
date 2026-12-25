//! 작업 폴더 안의 자리 하나(이슈 500). 되돌리기와 사본 뜨기가 여기를 지난다.
//!
//! 링크인지 확인한 뒤 경로를 처음부터 다시 따라가면, 그 사이 하위 폴더가 링크로 바뀌었을 때 폴더 밖에 쓴다.
//! 그래서 자리를 정할 때 뿌리 폴더 아래를 한 단계씩 링크를 따라가지 않고 열고, 일은 열어 둔 폴더 기준으로 한다.
//! 뿌리 폴더 자체는 링크여도 연다(사용자가 링크로 된 폴더를 고를 수 있다).
//! Windows 는 아직 경로로 한다(부르는 쪽의 링크 확인에 기댄다).
use std::fs::{FileTimes, Permissions};
use std::io;
use std::path::{Component, Path};

/// 내용과 함께 옮길 수정·접근 시각
fn times_of(meta: &std::fs::Metadata) -> FileTimes {
    let mut times = FileTimes::new();
    if let Ok(m) = meta.modified() {
        times = times.set_modified(m);
    }
    if let Ok(a) = meta.accessed() {
        times = times.set_accessed(a);
    }
    times
}

/// 뿌리 폴더 아래 경로를 상위 폴더 이름들과 마지막 이름으로 나눈다. `..` 가 있으면 거절한다
fn split<'a>(
    root: &Path,
    path: &'a Path,
) -> io::Result<(Vec<&'a std::ffi::OsStr>, &'a std::ffi::OsStr)> {
    let bad = || io::Error::from(io::ErrorKind::InvalidInput);
    let mut names = path
        .strip_prefix(root)
        .map_err(|_| bad())?
        .components()
        .map(|c| match c {
            Component::Normal(name) => Ok(name),
            _ => Err(bad()),
        })
        .collect::<io::Result<Vec<_>>>()?;
    let last = names.pop().ok_or_else(bad)?;
    Ok((names, last))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    File,
    Dir,
    Link,
    Other,
}

#[cfg(unix)]
mod imp {
    use super::*;
    use rustix::fs::{self as rfs, AtFlags, Mode, OFlags};
    use std::ffi::{OsStr, OsString};
    use std::fs::File;
    use std::os::fd::OwnedFd;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;
    use std::rc::Rc;

    pub struct Spot {
        dir: Rc<OwnedFd>,
        name: OsString,
    }

    fn open_dir(dir: &OwnedFd, name: &OsStr) -> io::Result<OwnedFd> {
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        Ok(rfs::openat(dir, name, flags, Mode::empty())?)
    }

    impl Spot {
        pub fn new(root: &Path, path: &Path) -> io::Result<Self> {
            let (above, name) = split(root, path)?;
            let mut dir: OwnedFd = File::open(root)?.into();
            for part in above {
                dir = open_dir(&dir, part)?;
            }
            Ok(Self {
                dir: Rc::new(dir),
                name: name.to_owned(),
            })
        }

        pub fn kind(&self) -> io::Result<Kind> {
            let stat = rfs::statat(&*self.dir, &*self.name, AtFlags::SYMLINK_NOFOLLOW)?;
            Ok(match rfs::FileType::from_raw_mode(stat.st_mode) {
                rfs::FileType::RegularFile => Kind::File,
                rfs::FileType::Directory => Kind::Dir,
                rfs::FileType::Symlink => Kind::Link,
                _ => Kind::Other,
            })
        }

        pub fn rename(&self, to: &Self) -> io::Result<()> {
            Ok(rfs::renameat(&*self.dir, &*self.name, &*to.dir, &*to.name)?)
        }

        pub fn remove_file(&self) -> io::Result<()> {
            Ok(rfs::unlinkat(&*self.dir, &*self.name, AtFlags::empty())?)
        }

        pub fn remove_dir(&self) -> io::Result<()> {
            Ok(rfs::unlinkat(&*self.dir, &*self.name, AtFlags::REMOVEDIR)?)
        }

        pub fn create_dir(&self) -> io::Result<()> {
            Ok(rfs::mkdirat(
                &*self.dir,
                &*self.name,
                Mode::from_raw_mode(0o777),
            )?)
        }

        /// 보통 파일이고 다른 이름(하드 링크)이 없으면 Finder '잠금'을 푼다
        #[cfg(target_os = "macos")]
        pub fn unlock(&self) -> io::Result<()> {
            use std::os::{fd::AsRawFd, macos::fs::MetadataExt, unix::fs::MetadataExt as _};
            let file = self.open()?;
            let meta = file.metadata()?;
            let locks = libc::UF_IMMUTABLE | libc::UF_APPEND;
            // SAFETY: file 은 이 호출 동안 열려 있다
            if meta.nlink() == 1
                && unsafe { libc::fchflags(file.as_raw_fd(), meta.st_flags() & !locks) } < 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        }

        #[cfg(not(target_os = "macos"))]
        pub fn unlock(&self) -> io::Result<()> {
            Ok(())
        }

        /// 읽으려고 연다. 링크를 따라가지 않고, 연 것이 보통 파일일 때만 돌려준다(FIFO 에서 멈추지 않는다)
        fn open(&self) -> io::Result<File> {
            let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
            let file = File::from(rfs::openat(&*self.dir, &*self.name, flags, Mode::empty())?);
            if !file.metadata()?.is_file() {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            Ok(file)
        }

        pub fn read(&self) -> io::Result<Vec<u8>> {
            let mut all = vec![];
            io::Read::read_to_end(&mut self.open()?, &mut all)?;
            Ok(all)
        }

        /// 폴더의 권한을 맞춘다
        pub fn set_mode(&self, mode: &Permissions) -> io::Result<()> {
            let dir = open_dir(&self.dir, &self.name)?;
            File::from(dir).set_permissions(Permissions::from_mode(mode.mode()))
        }

        pub fn remove_dir_all(&self) -> io::Result<()> {
            for child in self.children()? {
                match child.remove_tree() {
                    // 앞의 것과 함께 사라졌다: exFAT 는 `이름` 을 지우면 짝인 `._이름` 도 지운다
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    done => done?,
                }
            }
            self.remove_dir()
        }

        /// 폴더 안의 자리들
        pub fn children(&self) -> io::Result<Vec<Self>> {
            let dir = Rc::new(open_dir(&self.dir, &self.name)?);
            let mut all = vec![];
            for entry in rfs::Dir::read_from(&*dir)? {
                let name = OsStr::from_bytes(entry?.file_name().to_bytes()).to_owned();
                if name != "." && name != ".." {
                    let dir = Rc::clone(&dir);
                    all.push(Self { dir, name });
                }
            }
            Ok(all)
        }

        /// 폴더 `self` 안에서 `others` 와 같은 이름의 자리들
        pub fn like(&self, others: &[Self]) -> io::Result<Vec<Self>> {
            let dir = Rc::new(open_dir(&self.dir, &self.name)?);
            let same = |o: &Self| Self {
                dir: Rc::clone(&dir),
                name: o.name.clone(),
            };
            Ok(others.iter().map(same).collect())
        }

        pub fn name(&self) -> &OsStr {
            &self.name
        }

        /// 링크를 링크째 만든다
        pub fn copy_link(&self, to: &Self) -> io::Result<()> {
            let target = rfs::readlinkat(&*self.dir, &*self.name, vec![])?;
            Ok(rfs::symlinkat(&*target, &*to.dir, &*to.name)?)
        }

        /// 보통 파일을 비어 있는 자리에만 복사한다. 권한·시각·Finder 정보도 `fs::copy` 처럼 따라간다
        pub fn copy_file(&self, to: &Self) -> io::Result<()> {
            let src = self.open()?;
            copy_open(&src, to)?;
            // 시각을 못 옮겨도 실패로 보지 않는다(다음 비교가 해시로 확인할 뿐이다)
            if let Ok(meta) = src.metadata()
                && let Ok(made) = to.open()
            {
                let _ = made.set_times(times_of(&meta));
            }
            Ok(())
        }
    }

    /// 새 파일로만 연다. 이미 있거나 링크가 있으면 실패한다
    fn create(to: &Spot) -> io::Result<File> {
        let flags =
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let mode = Mode::from_raw_mode(0o600);
        Ok(rfs::openat(&*to.dir, &*to.name, flags, mode)?.into())
    }

    #[cfg(target_os = "macos")]
    fn copy_open(src: &File, to: &Spot) -> io::Result<()> {
        use std::os::fd::AsRawFd;
        match rfs::fclonefileat(src, &*to.dir, &*to.name, rfs::CloneFlags::empty()) {
            Ok(()) => return Ok(()),
            Err(rustix::io::Errno::EXIST) => return Err(io::ErrorKind::AlreadyExists.into()),
            Err(_) => {} // 복제를 못 하는 디스크(외장 exFAT 등)면 아래에서 내용을 옮긴다
        }
        let dst = create(to)?;
        // SAFETY: 두 파일은 이 호출 동안 열려 있고, 상태 값은 없어도 된다(NULL)
        let done = unsafe {
            libc::fcopyfile(
                src.as_raw_fd(),
                dst.as_raw_fd(),
                std::ptr::null_mut(),
                libc::COPYFILE_ACL
                    | libc::COPYFILE_STAT
                    | libc::COPYFILE_XATTR
                    | libc::COPYFILE_DATA,
            )
        };
        if done < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    #[cfg(not(target_os = "macos"))]
    fn copy_open(mut src: &File, to: &Spot) -> io::Result<()> {
        let mut dst = create(to)?;
        io::copy(&mut src, &mut dst)?;
        dst.set_permissions(src.metadata()?.permissions())
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    pub struct Spot(PathBuf);

    impl Spot {
        pub fn new(root: &Path, path: &Path) -> io::Result<Self> {
            split(root, path)?;
            Ok(Self(path.to_path_buf()))
        }

        pub fn kind(&self) -> io::Result<Kind> {
            let kind = fs::symlink_metadata(&self.0)?.file_type();
            Ok(if kind.is_symlink() {
                Kind::Link
            } else if kind.is_dir() {
                Kind::Dir
            } else if kind.is_file() {
                Kind::File
            } else {
                Kind::Other
            })
        }

        pub fn rename(&self, to: &Self) -> io::Result<()> {
            fs::rename(&self.0, &to.0)
        }

        pub fn remove_file(&self) -> io::Result<()> {
            // 폴더를 가리키는 링크는 폴더처럼 지운다
            fs::remove_file(&self.0).or_else(|e| match self.kind() {
                Ok(Kind::Link) => fs::remove_dir(&self.0),
                _ => Err(e),
            })
        }

        pub fn remove_dir(&self) -> io::Result<()> {
            fs::remove_dir(&self.0)
        }

        /// 표준 라이브러리는 Windows 에서도 연 폴더 기준으로 지우고 링크를 따라가지 않는다
        pub fn remove_dir_all(&self) -> io::Result<()> {
            fs::remove_dir_all(&self.0)
        }

        pub fn create_dir(&self) -> io::Result<()> {
            fs::create_dir(&self.0)
        }

        pub fn read(&self) -> io::Result<Vec<u8>> {
            if self.kind()? != Kind::File {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            fs::read(&self.0)
        }

        pub fn unlock(&self) -> io::Result<()> {
            crate::paths::unlock_tree(&self.0);
            Ok(())
        }

        pub fn set_mode(&self, mode: &Permissions) -> io::Result<()> {
            fs::set_permissions(&self.0, mode.clone())
        }

        pub fn children(&self) -> io::Result<Vec<Self>> {
            fs::read_dir(&self.0)?
                .map(|e| Ok(Self(e?.path())))
                .collect()
        }

        pub fn like(&self, others: &[Self]) -> io::Result<Vec<Self>> {
            let same = |o: &Self| Self(self.0.join(o.name()));
            Ok(others.iter().map(same).collect())
        }

        pub fn name(&self) -> &std::ffi::OsStr {
            self.0.file_name().unwrap_or_default()
        }

        pub fn copy_link(&self, to: &Self) -> io::Result<()> {
            let target = fs::read_link(&self.0)?;
            if fs::metadata(&self.0).is_ok_and(|m| m.is_dir()) {
                std::os::windows::fs::symlink_dir(target, &to.0)
            } else {
                std::os::windows::fs::symlink_file(target, &to.0)
            }
        }

        pub fn copy_file(&self, to: &Self) -> io::Result<()> {
            use std::os::windows::fs::OpenOptionsExt;
            const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
            if self.kind()? != Kind::File {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            if to.kind().is_ok() {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            fs::copy(&self.0, &to.0)?;
            let mut open = fs::OpenOptions::new();
            if let Ok(meta) = fs::metadata(&self.0)
                && let Ok(made) = open.access_mode(FILE_WRITE_ATTRIBUTES).open(&to.0)
            {
                let _ = made.set_times(times_of(&meta));
            }
            Ok(())
        }
    }
}

pub use imp::Spot;

impl Spot {
    /// 앱 데이터처럼 AI 가 쓸 수 없는 곳의 자리. 상위 폴더를 경로로 한 번에 연다(파일이 많을 때 빠름).
    /// 작업 폴더와, 거기서 링크째 옮겨 온 `undone/` 에는 쓰지 않는다
    pub fn trusted(path: &Path) -> io::Result<Self> {
        Self::new(path.parent().ok_or(io::ErrorKind::InvalidInput)?, path)
    }

    pub fn exists(&self) -> bool {
        self.kind().is_ok()
    }

    /// 링크는 링크째, 폴더는 통째로 복사한다
    pub fn copy_tree(&self, to: &Self) -> io::Result<()> {
        match self.kind()? {
            Kind::Link => self.copy_link(to),
            Kind::Dir => {
                to.create_dir()?;
                self.copy_inside(to)
            }
            _ => self.copy_file(to),
        }
    }

    /// 방금 만든 빈 폴더 `to` 에 안의 것을 모두 복사한다
    fn copy_inside(&self, to: &Self) -> io::Result<()> {
        let all = self.children()?;
        for (child, there) in all.iter().zip(to.like(&all)?) {
            // exFAT 는 확장 속성을 `._이름` 파일에 둔다: `이름` 을 복사할 때 이미 생겼으면 넘어간다
            let paired = child.name().as_encoded_bytes().starts_with(b"._")
                && child.kind()? == Kind::File
                && there.kind().is_ok_and(|k| k == Kind::File);
            if !paired {
                child.copy_tree(&there)?;
            }
        }
        Ok(())
    }

    /// 폴더면 안까지 지운다. 링크는 링크만 지운다
    pub fn remove_tree(&self) -> io::Result<()> {
        if self.kind()? != Kind::Dir {
            return self.remove_file();
        }
        self.remove_dir_all()
    }

    /// `self` 에 있고 `to` 에 없는 것만 복사한다
    pub fn fill(&self, to: &Self) -> io::Result<()> {
        let Ok(kind) = self.kind() else {
            return Ok(());
        };
        let Ok(there) = to.kind() else {
            return self.copy_tree(to);
        };
        if kind != there {
            return Err(io::ErrorKind::AlreadyExists.into()); // 링크로 바뀐 폴더를 따라가지 않는다
        }
        if kind == Kind::Dir {
            let all = self.children()?;
            for (child, there) in all.iter().zip(to.like(&all)?) {
                child.fill(&there)?;
            }
        }
        Ok(())
    }

    /// 옮긴다(1.x `shutil.move`). 다른 디스크라 이름 바꾸기가 안 되면 통째로 복사한 뒤 지운다.
    /// 받는 자리에 이미 무엇이 있으면 덮지 않고 오류로 둔다(그사이 다른 앱이 만든 파일일 수 있다).
    pub fn move_to(&self, to: &Self) -> io::Result<()> {
        if to.exists() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        match self.rename(to) {
            Err(e) if e.kind() == io::ErrorKind::CrossesDevices => self.move_by_copy(to),
            other => other,
        }
    }

    /// 어느 쪽이 실패해도 원본만 온전히 남긴다. 덜 지운 폴더는 복사본에서 채운다
    pub fn move_by_copy(&self, to: &Self) -> io::Result<()> {
        let copied = if self.kind()? == Kind::Dir {
            to.create_dir()?;
            self.copy_inside(to)
        } else {
            match self.copy_tree(to) {
                // 그사이 남이 만든 파일이다: 아래 정리가 지우지 않게 여기서 멈춘다
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(e),
                done => done,
            }
        };
        copied.and_then(|()| self.remove_tree()).inspect_err(|_| {
            if to.fill(self).is_ok() {
                let _ = to.remove_tree();
            }
        })
    }
}
