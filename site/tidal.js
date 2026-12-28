// Only the display runs in JavaScript. The WASM module supplies a packed
// projection of the native galaxies, including newly launched bodies.
async function startTidal() {
  const host = $('.tidal');
  const canvas = $('.field canvas');
  const gravity = $('#gravity');
  const control = data.simulations.find(lab => lab.key === 'astro-merger').controls[0];
  const bytes = Uint8Array.from(atob('{{wasm}}'), c => c.charCodeAt(0));
  const {instance: {exports: sim}} = await WebAssembly.instantiate(bytes);
  const gl = canvas.getContext('webgl2', {antialias: false, depth: false});
  if (!gl) return;

  function program(vertex, fragment) {
    const pipeline = gl.createProgram();
    function attach(type, source) {
      const shader = gl.createShader(type);
      gl.shaderSource(shader, '#version 300 es\n' + source);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(shader));
      gl.attachShader(pipeline, shader);
      gl.deleteShader(shader);
    }
    attach(gl.VERTEX_SHADER, vertex);
    attach(gl.FRAGMENT_SHADER, fragment);
    gl.linkProgram(pipeline);
    if (!gl.getProgramParameter(pipeline, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(pipeline));
    return pipeline;
  }

  // Accumulate projected stellar density in two channels. Draw the diffuse
  // light first, then resolve individual stars and trails at display resolution.
  function renderer() {
    const particles = program(`
      layout(location=0) in vec4 star;
      uniform vec3 scale;
      uniform bool diffuse;
      out vec3 tint;
      out vec2 light;
      void main() {
        gl_Position = vec4(star.xy * scale.xy, 0., 1.);
        float f = star.w;
        if (diffuse) {
          tint = star.z < 0. || f < 0. ? vec3(0.) : vec3(1.-star.z, star.z, 0.);
          light = vec2(0., -2.);
          gl_PointSize = 24.;
        } else if (star.z < 0.) {
          tint = vec3(.46, .83, 1.);
          light = vec2(f*f*.48, 0.);
          gl_PointSize = 4.*scale.z;
        } else if (f < 0.) {
          tint = f > -.3 ? vec3(.32,.78,1.) : vec3(1.,.69,.42);
          light = vec2(1., -1.);
          gl_PointSize = (f > -.3 ? 65. : 205.)*scale.z;
        } else {
          tint = mix(vec3(.38,.64,1.), vec3(1.,.64,.4), star.z);
          float power = .066 + .24*pow(f,4.) + 1.6*pow(f,48.);
          light = vec2(power, .004 + .009*f);
          gl_PointSize = (17. + 9.*f)*scale.z;
        }
      }`, `
      precision highp float;
      in vec3 tint;
      in vec2 light;
      out vec4 pixel;
      void main() {
        vec2 p = gl_PointCoord - .5;
        float r = dot(p,p);
        vec3 c;
        if (light.y < -1.5) {
          c = tint * (.019*exp(-18.*r));
        } else if (light.y < 0.) {
          c = tint * (.22*exp(-19.*r) + .45*exp(-290.*r))
              + vec3(1.,.93,.86)*1.6*exp(-3500.*r);
        } else if (light.y == 0.) {
          c = tint * light.x * exp(-16.*r);
        } else {
          vec3 core = mix(tint, vec3(1.), .54);
          c = tint * light.y * exp(-17.*r)
            + core * light.x * (exp(-1150.*r) + .096*exp(-104.*r));
          if (light.x > 1.52) {
            float spike = min(abs(p.x), abs(abs(p.x)*.5 - abs(p.y)*.866));
            c += core * (.24*exp(-70.*spike-18.*r));
          }
        }
        pixel = vec4(c,max(c.r,max(c.g,c.b)));
      }`);
    const clouds = program(`
      out vec2 uv;
      void main() {
        uv = vec2(gl_VertexID == 1 ? 2. : 0., gl_VertexID == 2 ? 2. : 0.);
        gl_Position = vec4(uv*2.-1., 0., 1.);
      }`, `
      precision highp float;
      in vec2 uv;
      uniform sampler2D density;
      uniform vec4 centers;
      uniform vec2 view;
      out vec4 pixel;
      float hash(vec2 p) {
        vec3 a = fract(p.xyx * vec3(.1031,.1030,.0973));
        a += dot(a, a.yzx + 33.33);
        return fract((a.x+a.y)*a.z);
      }
      float grain(vec2 p) {
        vec2 i = floor(p), f = smoothstep(0.,1.,fract(p));
        return mix(mix(hash(i), hash(i+vec2(1,0)), f.x),
                   mix(hash(i+vec2(0,1)), hash(i+1.), f.x), f.y);
      }
      vec3 gas(vec2 p, float mass, vec3 hue) {
        float d = dot(p,p);
        if (mass == 0. && d > 1.5) return vec3(0.);
        float noise = .46*grain(p*7.) + .3*grain(p*18.) + .18*grain(p*47.) + .12*grain(p*110.);
        float haze = .105*exp(-2.8*d) + .36*sqrt(mass);
        return mix(hue,vec3(1.,.75,.56),.45*mass) * haze * smoothstep(.13,.95,noise);
      }
      void main() {
        vec2 field = texture(density,uv).rg;
        vec2 xy = (2.*uv-1.)/view;
        vec3 color = gas(xy-centers.xy,field.x,vec3(.37,.6,1.))
                   + gas(xy-centers.zw,field.y,vec3(1.,.59,.34));
        vec2 grid = xy*46.;
        vec2 cell = floor(grid);
        float f = hash(cell);
        vec2 delta = fract(grid)-.2-.6*vec2(hash(cell+19.), hash(cell-37.));
        float a = pow(f,9.)*(.11+.66*pow(f,140.));
        color += vec3(.82,.88,1.) * a * exp(-dot(delta,delta)*85.);
        pixel = vec4(color,max(color.r,max(color.g,color.b)));
      }`);
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RG8, 384, 288);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    const field = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, field);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    const scale = gl.getUniformLocation(particles, 'scale');
    const diffuse = gl.getUniformLocation(particles, 'diffuse');
    const centers = gl.getUniformLocation(clouds, 'centers');
    const view = gl.getUniformLocation(clouds, 'view');
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 0, 0);
    gl.blendFunc(gl.ONE, gl.ONE);
    return (stars, count) => {
      const {width, height} = canvas;
      const size = unit * width / canvas.clientWidth;
      const sx = 2*size/width, sy = -2*size/height;
      gl.useProgram(particles);
      gl.bindFramebuffer(gl.FRAMEBUFFER, field);
      gl.viewport(0, 0, 384, 288);
      gl.uniform3f(scale, sx, sy, size/240);
      gl.uniform1i(diffuse, 1);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.bufferData(gl.ARRAY_BUFFER, stars, gl.DYNAMIC_DRAW);
      gl.enable(gl.BLEND);
      gl.drawArrays(gl.POINTS, 0, count);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.viewport(0, 0, width, height);
      gl.disable(gl.BLEND);
      gl.useProgram(clouds);
      gl.uniform4f(centers, stars[0], stars[1], stars[4], stars[5]);
      gl.uniform2f(view, sx, sy);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.enable(gl.BLEND);
      gl.useProgram(particles);
      gl.uniform1i(diffuse, 0);
      gl.drawArrays(gl.POINTS, 0, count);
    };
  }

  let draw = renderer();
  const motion = matchMedia('(prefers-reduced-motion: reduce)');
  let stats = new URLSearchParams(location.search).has('stats');
  let visible = false, playing = !motion.matches, launching = false;
  let yaw, pitch, tick, unit, drag, request, last, carry, dirty;
  let sampledAt = 0, frames = 0, compute = 0, edited = false;
  const play = $('#play');
  const hint = $('.hint');
  const aim = $('.aim');

  function invalidate() {
    dirty = true;
    if (visible && !document.hidden && !host.hidden && !request && !gl.isContextLost())
      request = requestAnimationFrame(frame);
  }
  function frame(now) {
    request = 0;
    if (!visible || document.hidden || host.hidden || gl.isContextLost()) {
      last = 0;
      return;
    }
    // A fixed 60 Hz clock keeps the encounter independent of refresh rate.
    const running = playing && !(drag && launching);
    if (!last) {
      sampledAt = now;
      frames = compute = 0;
    }
    if (running && last) carry += Math.min(3, (now - last) * .06);
    last = running ? now : 0;
    const steps = Math.floor(carry + .001);
    carry -= steps;
    if (steps || dirty) {
      dirty = false;
      tick += steps;
      // Replay the unattended demo, but never discard a visitor's experiment.
      if (!edited && tick >= 2160 && !drag) {
        sim.tidal_reset();
        tick = 0;
      }
      if (!edited && tick > 2120) canvas.style.opacity = Math.max(0, (2160-tick)/40);
      else if (tick < 40 && canvas.style.opacity) canvas.style.opacity = tick/40;
      else if (canvas.style.opacity) canvas.style.removeProperty('opacity');
      const start = stats && performance.now();
      const ptr = sim.tidal_frame(steps, gravity.valueAsNumber, yaw, pitch);
      const count = sim.tidal_count();
      const stars = new Float32Array(sim.memory.buffer, ptr, count * 4);
      if (stats) compute += performance.now() - start;
      draw(stars, count);
      if (!host.classList.contains('ready')) host.classList.add('ready');
      if (stats) {
        frames++;
        if (now - sampledAt >= 1000) {
          $('.stats').textContent = Math.round(1000*frames/(now-sampledAt)) + ' fps · Rust ' + (compute/frames).toFixed(2) + ' ms';
          sampledAt = now;
          frames = compute = 0;
        }
      }
    }
    if (running) request = requestAnimationFrame(frame);
  }
  function resize() {
    const w = canvas.clientWidth, h = canvas.clientHeight;
    if (!w || !h) return;
    const density = Math.min(2, devicePixelRatio, 1920/w);
    canvas.width = Math.round(w*density);
    canvas.height = Math.round(h*density);
    unit = Math.min(w/3.33, h/2.2);
    invalidate();
  }
  function setPlaying(value) {
    playing = value;
    last = 0;
    play.title = value ? 'Pause' : 'Play';
    play.setAttribute('aria-label', play.title);
    if (!value && stats) $('.stats').textContent = 'Paused';
    $('#play path').setAttribute('d', value ? 'M6 4h4v16H6zM14 4h4v16h-4z' : 'M6 4l13 8-13 8z');
    invalidate();
  }
  function selectLaunch(value) {
    launching = value;
    $('#orbit').setAttribute('aria-pressed', !value);
    $('#launch').setAttribute('aria-pressed', value);
    canvas.classList.toggle('launch', value);
    hint.textContent = value ? 'Drag and release to launch a star' : 'Drag to orbit';
  }
  function reset() {
    sim.tidal_reset();
    tick = carry = last = 0;
    yaw = .53;
    pitch = .89;
    gravity.value = control.value;
    updateGravity();
    edited = false;
    canvas.style.removeProperty('opacity');
    selectLaunch(false);
  }
  function orbit(dx, dy) {
    yaw += dx * 1.8;
    pitch = Math.max(-1.56, Math.min(1.56, pitch + dy * 1.8));
    invalidate();
  }
  function launch(x, y, u, v) {
    if (sim.tidal_launch(x,y,u,v)) {
      edited = true;
      setPlaying(true);
    }
    else hint.textContent = 'Reset to launch more stars';
  }
  gravity.min = control.min;
  gravity.max = control.max;
  gravity.step = .05;
  function updateGravity() {
    $('.transport output').textContent = gravity.valueAsNumber.toFixed(2) + '×';
    invalidate();
  }
  gravity.oninput = () => { edited = true; updateGravity(); };
  document.addEventListener('keydown', e => {
    if (e.key !== 'F' || !e.shiftKey || e.metaKey || e.ctrlKey || e.altKey ||
        e.repeat || !visible || e.target.matches('input') || $('dialog').open) return;
    stats = !stats;
    $('.stats').textContent = stats ? (playing ? 'Measuring…' : 'Paused') : '';
    last = 0;
  });
  play.onclick = () => setPlaying(!playing);
  $('#restart').onclick = reset;
  $('#orbit').onclick = () => selectLaunch(false);
  $('#launch').onclick = () => selectLaunch(true);
  canvas.onkeydown = e => {
    const delta = {ArrowLeft: [-.07,0], ArrowRight: [.07,0], ArrowUp: [0,-.07], ArrowDown: [0,.07]};
    if (delta[e.key]) orbit(...delta[e.key]);
    else if (e.key === ' ') setPlaying(!playing);
    else if (e.key === 'Enter' && launching) launch(-1,.6,.5,-.1);
    else return;
    e.preventDefault();
  };
  canvas.onpointerdown = e => {
    if (drag || e.button !== 0) return;
    canvas.setPointerCapture(e.pointerId);
    drag = {id: e.pointerId, x: e.offsetX, y: e.offsetY};
    if (launching) {
      const dot = aim.querySelector('circle');
      dot.setAttribute('cx', drag.x);
      dot.setAttribute('cy', drag.y);
      dot.setAttribute('visibility', 'visible');
    }
  };
  canvas.onpointermove = e => {
    if (drag?.id !== e.pointerId) return;
    if (launching) aim.querySelector('path').setAttribute('d', 'M'+drag.x+' '+drag.y+'L'+e.offsetX+' '+e.offsetY);
    else {
      orbit((e.offsetX-drag.x)/unit, (e.offsetY-drag.y)/unit);
      drag.x = e.offsetX;
      drag.y = e.offsetY;
    }
  };
  canvas.onpointerup = e => {
    if (drag?.id !== e.pointerId || !launching) return;
    const x = canvas.clientWidth/2, y = canvas.clientHeight/2;
    launch((drag.x-x)/unit, (drag.y-y)/unit, (e.offsetX-x)/unit, (e.offsetY-y)/unit);
  };
  canvas.onlostpointercapture = e => {
    if (drag?.id !== e.pointerId) return;
    drag = null;
    aim.querySelector('circle').setAttribute('visibility', 'hidden');
    aim.querySelector('path').removeAttribute('d');
    invalidate();
  };
  canvas.onwebglcontextlost = e => {
    e.preventDefault();
    host.classList.remove('ready');
  };
  canvas.onwebglcontextrestored = () => { draw = renderer(); resize(); };
  motion.addEventListener('change', () => setPlaying(!motion.matches));
  document.addEventListener('visibilitychange', () => { last = 0; invalidate(); });
  new ResizeObserver(resize).observe(canvas);
  new IntersectionObserver(entries => {
    visible = entries[entries.length - 1].isIntersecting;
    last = 0;
    invalidate();
  }).observe(canvas);
  reset();
  setPlaying(playing);
  resize();
}
startTidal().catch(error => console.warn('Using the Tidal bridges still', error));
