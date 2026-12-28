const scenes = all('.art img').map(image => {
  const lab = data.simulations.find(item => item.key === image.dataset.key);
  const button = add($('.thumbs'), 'button');
  button.setAttribute('aria-label', 'Show ' + lab.name);
  const thumb = add(button, 'img');
  thumb.alt = '';
  thumb.src = image.src;
  return {image, lab, button};
});
let current = 0;
function showScene(index) {
  current = (index + scenes.length) % scenes.length;
  scenes.forEach(({button, image}, i) => {
    button.setAttribute('aria-pressed', i === current);
    image.classList.toggle('active', i === current);
  });
  const {lab} = scenes[current];
  $('#scene-name').textContent = lab.name;
  $('#scene-group').textContent = lab.group;
  $('.tidal').hidden = lab.key !== 'astro-merger';
}
scenes.forEach(({button}, i) => button.onclick = () => showScene(i));
$('#prev').onclick = () => showScene(current - 1);
$('#next').onclick = () => showScene(current + 1);
$('.caption').onclick = () => showItem(scenes[current].lab);
showScene(0);
{{tidal}}
