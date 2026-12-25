//! 长任务运行控制（M6-7）。
//!
//! 取消、超时和成功是同一台单写状态机上的竞争：谁先赢得 `Active`，终态就由谁决定。
//! 令牌不序列化、不从命令参数构造；它只在内核与受信任宿主之间传递。

use std::sync::{Arc, Mutex};

use crate::error::CoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RunState {
    Active,
    Committing,
    Cancelled,
    TimedOut,
    Completed,
    Failed,
}

/// 发起取消请求的结果。`Accepted` 表示这次取消已经赢得终态，原调用最终只能报取消。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelDisposition {
    Accepted,
    /// 任务已进入提交，或已经结束；不能再撤下。
    AlreadyFinishing,
}

/// 运行在检查点观察到的中断原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interruption {
    Cancelled,
    TimedOut,
}

impl From<Interruption> for CoreError {
    fn from(value: Interruption) -> Self {
        match value {
            Interruption::Cancelled => CoreError::RunCancelled,
            Interruption::TimedOut => CoreError::RunTimedOut,
        }
    }
}

/// 一次可取消长任务的共享控制块。克隆共享同一终态。
#[derive(Debug, Clone)]
pub struct CancelToken {
    state: Arc<Mutex<RunState>>,
}

impl Default for CancelToken {
    fn default() -> Self {
        Self::new()
    }
}

impl CancelToken {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(RunState::Active)),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, RunState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 用户/调用方取消。只有仍 `Active` 的运行能被取消；提交或终态一律拒绝。
    pub fn cancel(&self) -> CancelDisposition {
        let mut state = self.lock();
        if *state == RunState::Active {
            *state = RunState::Cancelled;
            CancelDisposition::Accepted
        } else {
            CancelDisposition::AlreadyFinishing
        }
    }

    /// 宿主到点超时。和取消抢同一终态；任务已提交或已结束时失败。
    pub fn timeout(&self) -> bool {
        let mut state = self.lock();
        if *state == RunState::Active {
            *state = RunState::TimedOut;
            true
        } else {
            false
        }
    }

    /// 检查点：返回 `Err` 后调用方必须立刻停止并清理，不能继续写。
    pub fn check(&self) -> Result<(), Interruption> {
        match *self.lock() {
            RunState::Active | RunState::Committing | RunState::Completed => Ok(()),
            RunState::Cancelled => Err(Interruption::Cancelled),
            RunState::TimedOut => Err(Interruption::TimedOut),
            RunState::Failed => Err(Interruption::Cancelled),
        }
    }

    /// 成功提交的线性化点：原子抢占 `Active → Committing`。
    /// 调用后取消/超时都不能再撤下；提交体可以在锁外继续做最终交换。
    pub fn begin_commit(&self) -> Result<(), Interruption> {
        let mut state = self.lock();
        match *state {
            RunState::Active => {
                *state = RunState::Committing;
                Ok(())
            }
            RunState::Cancelled => Err(Interruption::Cancelled),
            RunState::TimedOut => Err(Interruption::TimedOut),
            RunState::Committing => Ok(()),
            RunState::Completed => Ok(()),
            RunState::Failed => Err(Interruption::Cancelled),
        }
    }

    pub fn commit_done(&self) {
        let mut state = self.lock();
        if *state == RunState::Committing {
            *state = RunState::Completed;
        }
    }

    /// 未提交的失败。已取消/超时/完成的运行不被覆盖。
    pub fn fail(&self) {
        let mut state = self.lock();
        if matches!(*state, RunState::Active | RunState::Committing) {
            *state = RunState::Failed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CancelDisposition, CancelToken, Interruption};

    #[test]
    fn cancellation_and_commit_have_one_winner() {
        let cancelled = CancelToken::new();
        assert_eq!(cancelled.cancel(), CancelDisposition::Accepted);
        assert_eq!(cancelled.check(), Err(Interruption::Cancelled));
        assert_eq!(
            cancelled.begin_commit(),
            Err(Interruption::Cancelled),
            "取消后的运行绝不能提交"
        );
        assert_eq!(cancelled.cancel(), CancelDisposition::AlreadyFinishing);

        let committed = CancelToken::new();
        committed.begin_commit().unwrap();
        assert_eq!(committed.cancel(), CancelDisposition::AlreadyFinishing);
        assert!(!committed.timeout());
        committed.commit_done();
        committed.fail();
        assert_eq!(committed.check(), Ok(()));
    }

    #[test]
    fn timeout_is_a_distinct_terminal_state() {
        let token = CancelToken::new();
        assert!(token.timeout());
        assert_eq!(token.check(), Err(Interruption::TimedOut));
        assert_eq!(token.cancel(), CancelDisposition::AlreadyFinishing);
        assert!(token.begin_commit().is_err());
    }
}
