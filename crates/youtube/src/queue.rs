//! طابور النشر: حالات المهمة، سياسة إعادة المحاولة، وتتبّع الحصة اليومية.
//!
//! الحصة اليومية تُحفظ على شكل [`DailyUsage`]، لأن يوتيوب يصفّرها كل يوم؛
//! أي يوم جديد (UTC) يصفّر العدّاد تلقائياً قبل حجز أي تكلفة.

use crate::quota::{QuotaTracker, COST_THUMBNAILS_SET, COST_VIDEOS_INSERT};
use crate::Error;
use serde::{Deserialize, Serialize};

/// أقصى عدد محاولات للمهمة قبل اعتبارها فاشلة.
pub const MAX_ATTEMPTS: i64 = 3;

/// حالة مهمة في طابور النشر.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueStatus {
    /// بانتظار دورها.
    Pending,
    /// قيد الرفع الآن.
    Running,
    /// رُفعت بنجاح.
    Done,
    /// فشلت بعد استهلاك المحاولات.
    Failed,
}

impl QueueStatus {
    /// القيمة المحفوظة في قاعدة البيانات.
    pub fn as_str(self) -> &'static str {
        match self {
            QueueStatus::Pending => "pending",
            QueueStatus::Running => "running",
            QueueStatus::Done => "done",
            QueueStatus::Failed => "failed",
        }
    }

    /// قراءة قيمة مخزّنة؛ أي قيمة غير معروفة تُعدّ بانتظار الدور.
    pub fn parse(value: &str) -> Self {
        match value {
            "running" => QueueStatus::Running,
            "done" => QueueStatus::Done,
            "failed" => QueueStatus::Failed,
            _ => QueueStatus::Pending,
        }
    }

    /// هل انتهت المهمة (نجحت أو فشلت)؟
    pub fn is_final(self) -> bool {
        matches!(self, QueueStatus::Done | QueueStatus::Failed)
    }
}

/// تكلفة مهمة نشر واحدة (الرفع + الصورة المصغّرة إن طُلبت).
pub fn publish_cost(thumbnail: bool) -> i64 {
    COST_VIDEOS_INSERT + if thumbnail { COST_THUMBNAILS_SET } else { 0 }
}

/// هل تجدر إعادة المحاولة بعد هذا العدد من المحاولات؟
pub fn should_retry(attempts: i64) -> bool {
    attempts > 0 && attempts < MAX_ATTEMPTS
}

/// تأخير إعادة المحاولة (ثوانٍ): 15 ثم 30 ثم 60 كحد أقصى.
pub fn retry_delay_secs(attempts: i64) -> u64 {
    let attempt = attempts.clamp(1, MAX_ATTEMPTS) as u32;
    (15_u64 << (attempt - 1)).min(60)
}

/// رقم اليوم (UTC) منذ epoch.
pub fn day_of(secs: i64) -> i64 {
    secs.div_euclid(86_400)
}

/// استهلاك الحصة في يوم واحد.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyUsage {
    /// رقم اليوم (UTC).
    pub day: i64,
    /// الوحدات المستهلكة في هذا اليوم.
    pub used: i64,
}

impl DailyUsage {
    /// استهلاك فارغ ليوم معيّن.
    pub fn new(day: i64) -> Self {
        DailyUsage { day, used: 0 }
    }

    /// المتبقي من الحصة.
    pub fn remaining(&self, limit: i64) -> i64 {
        (limit.max(0) - self.used).max(0)
    }

    /// بدء يوم جديد: تصفير الاستهلاك عند تغيّر اليوم.
    pub fn rollover(&mut self, day: i64) {
        if day != self.day {
            self.day = day;
            self.used = 0;
        }
    }

    /// حجز تكلفة عملية، ويرفض إن كانت الحصة لا تكفي.
    pub fn reserve(&mut self, day: i64, cost: i64, limit: i64) -> Result<(), Error> {
        self.rollover(day);
        let mut tracker = QuotaTracker::with_used(limit, self.used);
        tracker.charge(cost)?;
        self.used = tracker.used();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quota::{COST_THUMBNAILS_SET, COST_VIDEOS_INSERT, DEFAULT_DAILY_QUOTA};

    #[test]
    fn retries_are_bounded() {
        assert!(should_retry(1));
        assert!(should_retry(MAX_ATTEMPTS - 1));
        assert!(!should_retry(MAX_ATTEMPTS));
        assert!(!should_retry(0));
        assert_eq!(retry_delay_secs(1), 15);
        assert_eq!(retry_delay_secs(2), 30);
        assert_eq!(retry_delay_secs(9), 60);
    }

    #[test]
    fn publish_cost_includes_the_thumbnail() {
        assert_eq!(publish_cost(false), COST_VIDEOS_INSERT);
        assert_eq!(publish_cost(true), COST_VIDEOS_INSERT + COST_THUMBNAILS_SET);
    }

    #[test]
    fn a_new_day_resets_usage() {
        let mut usage = DailyUsage::new(day_of(1_700_000_000));
        let day = usage.day;
        usage
            .reserve(day, 1_000, DEFAULT_DAILY_QUOTA)
            .expect("reserve");
        assert_eq!(usage.remaining(DEFAULT_DAILY_QUOTA), 9_000);

        let tomorrow = day + 1;
        usage
            .reserve(tomorrow, 1_000, DEFAULT_DAILY_QUOTA)
            .expect("reserve");
        assert_eq!(usage.day, tomorrow);
        assert_eq!(usage.used, 1_000);
    }

    #[test]
    fn refuses_more_than_the_daily_quota() {
        let day = day_of(1_700_000_000);
        let mut usage = DailyUsage::new(day);
        usage
            .reserve(day, DEFAULT_DAILY_QUOTA, DEFAULT_DAILY_QUOTA)
            .expect("full quota");
        assert!(matches!(
            usage.reserve(day, 1, DEFAULT_DAILY_QUOTA),
            Err(Error::QuotaExceeded { remaining: 0, .. })
        ));
    }

    #[test]
    fn status_round_trips() {
        for status in [
            QueueStatus::Pending,
            QueueStatus::Running,
            QueueStatus::Done,
            QueueStatus::Failed,
        ] {
            assert_eq!(QueueStatus::parse(status.as_str()), status);
        }
        assert_eq!(QueueStatus::parse("غير معروف"), QueueStatus::Pending);
        assert!(QueueStatus::Done.is_final());
        assert!(QueueStatus::Failed.is_final());
        assert!(!QueueStatus::Running.is_final());
    }
}
