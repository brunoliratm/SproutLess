// The local preview and the HTTP site use the same passive script packages.
// document.currentScript keeps parallel responses tied to their own selection.
function sproutData(encoded) {
  document.currentScript.bytes = typeof Uint8Array.fromBase64 === 'function'
    ? Uint8Array.fromBase64(encoded)
    : Uint8Array.from(atob(encoded), c => c.charCodeAt(0));
}

function readPackage(src) {
  return new Promise((resolve, reject) => {
    const script = document.createElement('script');
    script.src = src;
    script.onload = script.onerror = () => {
      script.remove();
      if (script.bytes) resolve(script.bytes);
      else reject(new Error('Não foi possível abrir '+src));
    };
    document.head.append(script);
  });
}

function characterStage(model) {
  const canvas = model.querySelector('canvas');
  let engine, viewer, context, request, active, visible = false;
  let raf, last, time = 0, age = -1, turn = 0, target = 0, sequence = 0;

  function stop() {
    cancelAnimationFrame(raf);
    last = undefined;
  }
  function frame(now) {
    const elapsed = last === undefined ? 0 : (now - last) / 1000;
    if (last === undefined || elapsed >= 0.031) {
      last = now;
      // Only the cloth and foliage physics need a bounded timestep.
      // Keep the three phases on time even below ten frames per second.
      const dt = Math.min(elapsed, 0.1);
      time += dt;
      if (age >= 0) age += elapsed;
      turn += (target - turn) * (1 - Math.exp(-7 * dt));
      let surge = age >= 0.85 && age < 3.4;
      if (viewer && active === request.id) {
        try {
          const amount = reduced.matches
            ? viewer.frame(0, 0, surge ? 1.5 : -1, 0)
            : viewer.frame(time, dt, age, turn);
          surge = amount > 0.05;
          model.classList.add('live');
        } catch {
          fallback();
        }
      }
      model.classList.toggle('surging', surge);
      if (age >= 3.4) age = -1;
    }
    if (age >= 0 || (viewer && !reduced.matches)) raf = requestAnimationFrame(frame);
  }
  function fallback() {
    model.classList.remove('live');
    viewer?.free();
    viewer = null;
    active = null;
  }
  async function play() {
    const ticket = ++sequence;
    stop();
    if (!visible || !request) return;
    const selected = request;
    // A selection made during a graphics reset still cycles through the
    // illustrated forms. The restored context will load the latest model.
    if (active !== selected.id && !selected.failed && !context?.isContextLost()) {
      try {
        if (!engine) {
          context = canvas.getContext('webgl2', {alpha:true, antialias:true, failIfMajorPerformanceCaveat:true});
          if (!context) throw new Error('WebGL 2');
          engine = readPackage('media/Elenco/motor.js')
            .then(bytes => sproutViewer({module_or_path:bytes}));
        }
        const [, bytes] = await Promise.all([engine, selected.bytes ??= readPackage(actorFiles[selected.id])]);
        if (ticket !== sequence || context.isContextLost()) return;
        viewer ??= new sproutViewer.Vitrine(context);
        viewer.select(bytes);
        active = selected.id;
        selected.bytes = null;
      } catch {
        if (ticket !== sequence) return;
        selected.failed = true;
        fallback();
      }
    }
    stop();
    if (visible) raf = requestAnimationFrame(frame);
  }
  watchSection(model.parentElement, value => {
    if (value === visible) return;
    visible = value;
    play();
  });
  reduced.addEventListener('change', play);
  canvas.addEventListener('webglcontextlost', event => {
    event.preventDefault();
    ++sequence;
    stop();
    fallback();
    if (visible) raf = requestAnimationFrame(frame);
  });
  canvas.addEventListener('webglcontextrestored', () => {
    if (request) request.failed = false;
    play();
  });
  model.parentElement.addEventListener('pointermove', e => {
    if (e.pointerType !== 'mouse') return;
    const rect = model.parentElement.getBoundingClientRect();
    target = ((e.clientX - rect.left) / rect.width - 0.5) * 0.85;
  });
  model.parentElement.addEventListener('pointerleave', () => { target = 0; });
  return (id, transform) => {
    request = {id};
    age = transform ? 0 : -1;
    model.classList.remove('surging');
    model.classList.toggle('live', active === id);
    model.style.setProperty('--still', 'url('+picture(id,'-surto')+')');
    play();
  };
}
