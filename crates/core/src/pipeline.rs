//! آلة حالة الـ pipeline لفيديو واحد.
//!
//! كل مرحلة تنتقل بين الحالات وفق قواعد صريحة، حتى لا تقفز الواجهة إلى حالة
//! غير ممكنة بعد إعادة تشغيل التطبيق أو بعد فشل مرحلة.

use crate::stage::{Stage, StageMode, StageStatus};
use crate::{Error, Result};

/// حالة مرحلة واحدة مع آخر رسالة عرضت للمستخدم.
#[derive(Debug, Clone, Default)]
pub struct StageState {
    /// الحالة الحالية.
    pub status: StageStatus,
    /// وضع التشغيل (تلقائي / بانتظار الموافقة).
    pub mode: StageMode,
    /// آخر رسالة خطأ أو تقدم.
    pub message: Option<String>,
}

/// آلة حالة الـ pipeline.
#[derive(Debug, Clone)]
pub struct Pipeline {
    stages: [StageState; Stage::ALL.len()],
}

impl Default for Pipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl Pipeline {
    /// pipeline جديد بكل المراحل في حالة الخمول.
    pub fn new() -> Self {
        Pipeline {
            stages: std::array::from_fn(|_| StageState::default()),
        }
    }

    /// حالة مرحلة معيّنة.
    pub fn state(&self, stage: Stage) -> &StageState {
        &self.stages[stage.index()]
    }

    /// تغيير وضع تشغيل مرحلة.
    pub fn set_mode(&mut self, stage: Stage, mode: StageMode) {
        self.stages[stage.index()].mode = mode;
    }

    /// بدء مرحلة (من الخمول، أو بعد خطأ، أو بعد إعادة المراجعة).
    pub fn begin(&mut self, stage: Stage) -> Result<()> {
        let state = &mut self.stages[stage.index()];
        match state.status {
            StageStatus::Idle | StageStatus::Error | StageStatus::AwaitingReview => {
                state.status = StageStatus::Running;
                state.message = None;
                Ok(())
            }
            StageStatus::Running | StageStatus::Done => Err(Error::InvalidTransition {
                stage,
                status: state.status,
            }),
        }
    }

    /// إنهاء المرحلة بنجاح، أو تحويلها للمراجعة حسب وضعها.
    pub fn finish(&mut self, stage: Stage) -> Result<StageStatus> {
        let state = &mut self.stages[stage.index()];
        if state.status != StageStatus::Running {
            return Err(Error::InvalidTransition {
                stage,
                status: state.status,
            });
        }
        state.status = match state.mode {
            StageMode::Auto => StageStatus::Done,
            StageMode::Review => StageStatus::AwaitingReview,
        };
        Ok(state.status)
    }

    /// موافقة المستخدم على مرحلة كانت بانتظار المراجعة.
    pub fn approve(&mut self, stage: Stage) -> Result<()> {
        let state = &mut self.stages[stage.index()];
        if state.status != StageStatus::AwaitingReview {
            return Err(Error::InvalidTransition {
                stage,
                status: state.status,
            });
        }
        state.status = StageStatus::Done;
        Ok(())
    }

    /// تسجيل فشل المرحلة برسالة عربية.
    pub fn fail(&mut self, stage: Stage, message: impl Into<String>) {
        let state = &mut self.stages[stage.index()];
        state.status = StageStatus::Error;
        state.message = Some(message.into());
    }

    /// إعادة ضبط مرحلة إلى الخمول.
    pub fn reset(&mut self, stage: Stage) {
        let state = &mut self.stages[stage.index()];
        state.status = StageStatus::Idle;
        state.message = None;
    }

    /// هل انتهت كل المراحل بنجاح؟
    pub fn is_complete(&self) -> bool {
        self.stages
            .iter()
            .all(|stage| stage.status == StageStatus::Done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_mode_finishes_directly() {
        let mut pipeline = Pipeline::new();
        assert!(pipeline.begin(Stage::Script).is_ok());
        assert_eq!(pipeline.finish(Stage::Script), Ok(StageStatus::Done));
        assert_eq!(pipeline.state(Stage::Script).status, StageStatus::Done);
    }

    #[test]
    fn review_mode_waits_for_approval() {
        let mut pipeline = Pipeline::new();
        pipeline.set_mode(Stage::Voice, StageMode::Review);
        assert!(pipeline.begin(Stage::Voice).is_ok());
        assert_eq!(
            pipeline.finish(Stage::Voice),
            Ok(StageStatus::AwaitingReview)
        );
        assert!(pipeline.approve(Stage::Voice).is_ok());
        assert_eq!(pipeline.state(Stage::Voice).status, StageStatus::Done);
    }

    #[test]
    fn invalid_transitions_are_reported() {
        let mut pipeline = Pipeline::new();
        assert!(pipeline.begin(Stage::Script).is_ok());
        assert!(pipeline.begin(Stage::Script).is_err());
        assert!(pipeline.approve(Stage::Script).is_err());
        assert!(!pipeline.is_complete());
    }

    #[test]
    fn failure_can_be_retried_after_reset() {
        let mut pipeline = Pipeline::new();
        assert!(pipeline.begin(Stage::Render).is_ok());
        pipeline.fail(Stage::Render, "تعذّر تشغيل ffmpeg");
        assert_eq!(pipeline.state(Stage::Render).status, StageStatus::Error);
        assert!(pipeline.begin(Stage::Render).is_ok());
        pipeline.reset(Stage::Render);
        assert_eq!(pipeline.state(Stage::Render).status, StageStatus::Idle);
    }
}
