//! Windows 작업 개체(Job Object, 이슈 430). 띄운 프로세스와 거기서 갈라져 나온 하위 프로세스를 번호가 아니라 개체로 묶는다.
//! `taskkill /T` 는 이미 끝난 pid 의 하위 프로세스를 찾지 못하고, 그 pid 가 다시 쓰였으면 남의 프로세스를 끝낸다.
//!
//! 묶음에서 벗어나 띄우기(CREATE_BREAKAWAY_FROM_JOB)는 허락하지 않는다: 허락하면 중지해도 남는 프로세스가 생긴다.
//! 유닉스의 프로세스 그룹과 같게, 우두머리가 스스로 끝났을 때 남은 하위 프로세스는 건드리지 않는다.

use std::collections::HashMap;
use std::os::windows::io::RawHandle;
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
    JobObjectBasicAccountingInformation, QueryInformationJobObject, TerminateJobObject,
};

struct Job(HANDLE);

// 안전: 작업 개체 핸들은 어느 스레드에서 써도 된다
unsafe impl Send for Job {}

impl Drop for Job {
    fn drop(&mut self) {
        // 안전: 우리가 만든 핸들을 한 번만 닫는다
        unsafe {
            CloseHandle(self.0);
        }
    }
}

impl Job {
    fn holding(process: RawHandle) -> Option<Job> {
        // 안전: 만든 핸들을 바로 Job 이 쥐고, 넘기는 구조체와 크기가 맞는다
        unsafe {
            let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if h.is_null() {
                return None;
            }
            let job = Job(h);
            (AssignProcessToJobObject(h, process as HANDLE) != 0).then_some(job)
        }
    }

    /// 묶음에 살아 있는 프로세스 수
    fn alive(&self) -> u32 {
        let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        // 안전: 넘기는 구조체와 크기가 맞는다
        let ok = unsafe {
            QueryInformationJobObject(
                self.0,
                JobObjectBasicAccountingInformation,
                (&raw mut info).cast(),
                size_of_val(&info) as u32,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 { 0 } else { info.ActiveProcesses }
    }
}

static JOBS: Mutex<Option<HashMap<u32, Job>>> = Mutex::new(None);

/// 막 띄운 프로세스를 새 묶음에 넣는다. 다 끝난 묶음은 이때 치운다.
/// 그 전에 만든 하위 프로세스는 묶음 밖에 남으므로, 다른 일보다 먼저 넣는다
pub fn adopt(pid: u32, process: RawHandle) {
    let job = Job::holding(process);
    let mut jobs = JOBS.lock().unwrap_or_else(|e| e.into_inner());
    let jobs = jobs.get_or_insert_default();
    jobs.retain(|_, j| j.alive() > 0);
    if let Some(job) = job {
        jobs.insert(pid, job);
    }
}

/// 묶음을 바로 끝낸다. 그 번호로 만든 묶음이 없으면 false
pub fn end(pid: u32) -> bool {
    let jobs = JOBS.lock().unwrap_or_else(|e| e.into_inner());
    jobs.as_ref()
        .and_then(|j| j.get(&pid))
        // 안전: 쥐고 있는 핸들이다
        .is_some_and(|j| unsafe { TerminateJobObject(j.0, 1) } != 0)
}
