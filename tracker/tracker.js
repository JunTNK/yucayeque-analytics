(() => {
  const script = document.currentScript;
  const siteId = script?.dataset.siteId;
  if (!script || !siteId) return;

  const endpoint = new URL("/api/events", script.src).href;
  const referrer = document.referrer
    ? new URL(document.referrer).origin
    : null;
  const payload = JSON.stringify({
    site_id: siteId,
    path: window.location.pathname,
    referrer,
  });

  fetch(endpoint, {
    method: "POST",
    mode: "no-cors",
    credentials: "omit",
    keepalive: true,
    body: payload,
  }).catch(() => {
    // The tracker must not interrupt the host page if analytics is unavailable.
  });
})();
