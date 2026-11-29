// فحص بسيط أن الخادم المحلي (وضع --web) يعمل. الواجهة الكاملة في المرحلة التالية.
(async () => {
  const status = document.getElementById("status");
  const version = document.getElementById("version");
  try {
    const response = await fetch("/api/health");
    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }
    const health = await response.json();
    status.textContent = "المحرك متصل";
    version.textContent = health.version;
  } catch (error) {
    status.textContent = "لا يوجد خادم محلي — شغّل التطبيق بوضع --web";
    console.warn("health check failed", error);
  }
})();
