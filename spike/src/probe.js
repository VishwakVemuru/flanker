(() => {
  const p = document.querySelector('#movie_player'), v = document.querySelector('video');
  const keys = o => ['adPlacements', 'adSlots', 'playerAds'].filter(k => o && o[k] !== undefined);
  let live = null; try { live = p.getPlayerResponse(); } catch (e) {}
  return {
    url: location.href, title: document.title,
    adShowing: !!p && (p.classList.contains('ad-showing') || p.classList.contains('ad-interrupting')),
    initialAdFields: keys(window.ytInitialPlayerResponse), liveAdFields: keys(live),
    playability: live?.playabilityStatus?.status ?? null,
    reason: live?.playabilityStatus?.reason ?? null,
    enforcement: !!document.querySelector('ytd-enforcement-message-view-model'),
    pageAds: [...document.querySelectorAll('ytd-ad-slot-renderer,#player-ads,ytd-promoted-sparkles-web-renderer')].filter(e => e.offsetHeight > 0).length,
    t: v ? +v.currentTime.toFixed(1) : null, dur: v ? +(v.duration || 0).toFixed(1) : null, paused: v ? v.paused : null
  };
})()
