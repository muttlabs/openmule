// Counts a page view on openmule.net: which page, the site that linked to it and
// any utm_* tags. No cookies, no identifiers, nothing stored on the device; only
// daily totals are kept. This is the website: the openmule client reports nothing.
if (location.hostname === 'openmule.net') {
  const params = new URLSearchParams(location.search);
  const utm = Object.fromEntries([...params].filter(([key]) => key.startsWith('utm_')));
  const ref = document.referrer ? new URL(document.referrer).hostname : '';
  const nav = performance.getEntriesByType('navigation')[0]?.type;
  navigator.sendBeacon('https://muttlabs.io/api/hit', JSON.stringify({ path: location.pathname, ref, nav, utm }));
}
