{
  const video = $('.film video');
  // Keep the large payload after the poster, download links and searchable catalog.
  const movie = '{{movie}}';
  video.src = Uint8Array.fromBase64
    ? URL.createObjectURL(new Blob([Uint8Array.fromBase64(movie)], {type: 'video/mp4'}))
    : 'data:video/mp4;base64,' + movie;
  const experiments = [...data.simulations, ...data.studies];
  const clips = data.reel.map(key => experiments.find(item => item.key === key));
  const motion = matchMedia('(prefers-reduced-motion: reduce)');
  const play = $('#play');
  let playing = !motion.matches;
  let visible = false;
  let current = -1;
  const number = n => String(n).padStart(2, '0');
  $('.counter span').textContent = number(clips.length);
  const markers = clips.map((clip, index) => {
    const button = add($('.timeline'), 'button');
    button.title = clip.name;
    button.disabled = true;
    button.setAttribute('aria-label', 'Pause on ' + clip.name);
    button.onclick = () => {
      playing = false;
      sync();
      video.currentTime = (index + .5) * video.duration / clips.length;
      update(index);
    };
    return button;
  });

  // Derive timing from the encoded movie, including any rounding to whole frames.
  video.onloadedmetadata = () => {
    for (const marker of markers) marker.disabled = false;
  };
  function showTime(seconds) {
    if (!Number.isFinite(video.duration) || !video.duration) return;
    update(Math.min(clips.length - 1, Math.floor(seconds * clips.length / video.duration)));
  }
  function update(index) {
    if (index === current) return;
    markers[current]?.removeAttribute('aria-current');
    current = index;
    markers[index].setAttribute('aria-current', 'true');
    $('.counter b').textContent = number(index + 1);
    $('#scene-name').textContent = clips[index].name;
    $('#scene-group').textContent = clips[index].group;
  }
  function sync() {
    if (playing && visible && !document.hidden && !dialog.open) {
      video.play().catch(error => {
        if (error.name !== 'AbortError') playing = false;
      });
    } else video.pause();
  }
  function playback() {
    play.setAttribute('aria-label', video.paused ? 'Play reel' : 'Pause reel');
    $('#play path').setAttribute('d', video.paused ? 'M6 3l14 9-14 9z' : 'M5 4h5v16H5zM14 4h5v16h-5z');
  }
  function frame(_, {mediaTime}) {
    showTime(mediaTime);
    video.requestVideoFrameCallback(frame);
  }
  update(0);
  if (video.requestVideoFrameCallback) video.requestVideoFrameCallback(frame);
  else video.ontimeupdate = () => showTime(video.currentTime);
  video.onplay = video.onpause = playback;
  play.onclick = () => {
    playing = video.paused;
    sync();
  };
  $('.caption').onclick = () => {
    showItem(clips[current]);
    sync();
  };
  dialog.addEventListener('close', sync);
  document.addEventListener('visibilitychange', sync);
  motion.onchange = () => {
    playing = !motion.matches;
    sync();
  };
  new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting;
    sync();
  }).observe($('.hero'));
}
