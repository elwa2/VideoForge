//! تكلفة عمليات YouTube Data API v3 وتتبّع الحصة اليومية.

use crate::Error;

/// الحصة اليومية الافتراضية.
pub const DEFAULT_DAILY_QUOTA: i64 = 10_000;

/// `channels.list` (تكلفة منخفضة).
pub const COST_CHANNELS_LIST: i64 = 1;
/// `playlistItems.list`.
pub const COST_PLAYLIST_ITEMS_LIST: i64 = 1;
/// `videos.list`.
pub const COST_VIDEOS_LIST: i64 = 1;
/// `videos.insert` — أغلى عملية في التطبيق.
pub const COST_VIDEOS_INSERT: i64 = 1600;
/// `thumbnails.set`.
pub const COST_THUMBNAILS_SET: i64 = 50;
/// `search.list` — ممنوع استخدامه في تحليل القناة.
pub const COST_SEARCH_LIST: i64 = 100;

/// متتبّع استهلاك الحصة.
#[derive(Debug, Clone)]
pub struct QuotaTracker {
    limit: i64,
    used: i64,
}

impl QuotaTracker {
    /// متتبّع جديد بحد يومي معيّن.
    pub fn new(limit: i64) -> Self {
        QuotaTracker {
            limit: limit.max(0),
            used: 0,
        }
    }

    /// متتبّع بحالة مستهلكة محفوظة (استئناف بعد إعادة تشغيل التطبيق).
    pub fn with_used(limit: i64, used: i64) -> Self {
        let limit = limit.max(0);
        QuotaTracker {
            limit,
            used: used.clamp(0, limit),
        }
    }

    /// الحد اليومي.
    pub fn limit(&self) -> i64 {
        self.limit
    }

    /// المستهلك اليوم.
    pub fn used(&self) -> i64 {
        self.used
    }

    /// المتبقي اليوم.
    pub fn remaining(&self) -> i64 {
        (self.limit - self.used).max(0)
    }

    /// هل تكفي الحصة لعملية بتكلفة معيّنة؟
    pub fn can_afford(&self, cost: i64) -> bool {
        self.remaining() >= cost.max(0)
    }

    /// خصم تكلفة عملية، أو رفضها إن كانت الحصة لا تكفي.
    pub fn charge(&mut self, cost: i64) -> Result<(), Error> {
        let cost = cost.max(0);
        if !self.can_afford(cost) {
            return Err(Error::QuotaExceeded {
                cost,
                remaining: self.remaining(),
            });
        }
        self.used += cost;
        Ok(())
    }

    /// تصفير العدّاد في بداية يوم جديد.
    pub fn reset(&mut self) {
        self.used = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charges_and_reports_remaining() {
        let mut tracker = QuotaTracker::new(DEFAULT_DAILY_QUOTA);
        assert!(tracker.charge(COST_VIDEOS_INSERT).is_ok());
        assert_eq!(tracker.remaining(), 8_400);
        assert_eq!(tracker.used(), COST_VIDEOS_INSERT);
    }

    #[test]
    fn refuses_when_quota_is_low() {
        let mut tracker = QuotaTracker::new(COST_VIDEOS_INSERT);
        assert!(tracker.can_afford(COST_VIDEOS_INSERT));
        tracker.charge(COST_VIDEOS_INSERT).expect("first video");
        assert!(!tracker.can_afford(COST_VIDEOS_INSERT));
        assert!(matches!(
            tracker.charge(COST_VIDEOS_INSERT),
            Err(Error::QuotaExceeded { .. })
        ));
    }

    #[test]
    fn channel_analysis_stays_cheap() {
        // القناة: channels.list + playlistItems.list + videos.list (صفحات قليلة).
        let cost = COST_CHANNELS_LIST + COST_PLAYLIST_ITEMS_LIST + 2 * COST_VIDEOS_LIST;
        assert!(cost < 10);
        assert!(COST_SEARCH_LIST > cost);
    }

    #[test]
    fn resumes_from_stored_usage() {
        let tracker = QuotaTracker::with_used(DEFAULT_DAILY_QUOTA, 4_000);
        assert_eq!(tracker.used(), 4_000);
        assert_eq!(tracker.remaining(), 6_000);
        // القيمة المحفوظة لا تتجاوز الحد.
        let clamped = QuotaTracker::with_used(100, 500);
        assert_eq!(clamped.remaining(), 0);
    }

    #[test]
    fn reset_clears_usage() {
        let mut tracker = QuotaTracker::new(DEFAULT_DAILY_QUOTA);
        tracker.charge(50).expect("charge");
        tracker.reset();
        assert_eq!(tracker.used(), 0);
        assert_eq!(tracker.remaining(), DEFAULT_DAILY_QUOTA);
    }
}
