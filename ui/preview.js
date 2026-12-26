const $ = id => document.getElementById(id);
const { presets, initial, unplug } = JSON.parse($('data').textContent);
const choices = [initial, ...presets.filter(l => JSON.stringify(l) !== JSON.stringify(initial))];
const canvas = $('canvas');
const probe = $('probe');
const label = id => id[0].toUpperCase() + id.slice(1).replaceAll('-', ' ');
const format = new Intl.NumberFormat('en-US').format;
const presetsBySize = new Set(Array.from($('size').options, option => option.value));
const percent = (pixels, total) => {
  const basisPoints = Math.round((pixels * 10000) / total);
  if (pixels > 0 && basisPoints === 0) return '<0.01%';
  if (pixels < total && basisPoints === 10000) return '>99.99%';
  return basisPoints / 100 + '%';
};
const dropped = m => detached && m.id === target;
const primary = m => !m.x && !m.y;
const coords = ['x', 'y', 'width', 'height'];
// Changing the reference display translates the corner, never the dimensions.
const offset = key => (key === 'x' || key === 'y' ? origin[key] : 0);
const ink = ['#b2b2b2', '#eeeeee', '#888888', '#cdcdcd', '#a2a2a2', '#dadada', '#969696', '#c2c2c2'];
let origin, saved;
let shares, lastSize, frame;
let current, target, detached, rect, transform, drag, toast;

function activate(index, remove) {
  current = choices[index];
  $('layout').selectedIndex = index;
  $('title').textContent = current.name;
  target = remove || current.monitors.at(-1).id;
  detached = Boolean(remove);
  $('target').replaceChildren(...current.monitors.map(m => new Option(label(m.id), m.id)));
  origin = current.monitors.find(primary);
  $('origin').replaceChildren(
    ...current.monitors.map(m => new Option(label(m.id) + (primary(m) ? ' (primary)' : ''), m.id))
  );
  prepareShares();
  centerProbe();
  render();
}

// Start with a familiar window split evenly across two adjacent displays.
function centerProbe() {
  const m = current.monitors.find(m => m.id === target);
  const width = Math.min(1280, m.width);
  const height = Math.min(720, m.height);
  rect = {
    x: m.x + Math.floor((m.width - width) / 2),
    y: m.y + Math.floor((m.height - height) / 2),
    width,
    height,
  };
  for (const n of current.monitors) {
    if (m === n) continue;
    const top = Math.max(m.y, n.y);
    const bottom = Math.min(m.y + m.height, n.y + n.height);
    const left = Math.max(m.x, n.x);
    const right = Math.min(m.x + m.width, n.x + n.width);
    if (left === right && bottom - top >= height && n.width * 2 >= width) {
      rect.x = left - Math.floor(width / 2);
      rect.y = Math.floor((top + bottom - height) / 2);
      return;
    }
    if (top === bottom && right - left >= width && n.height * 2 >= height) {
      rect.x = Math.floor((left + right - width) / 2);
      rect.y = top - Math.floor(height / 2);
      return;
    }
  }
}

function area(m, x) {
  const w = Math.min(x + rect.width, m.x + m.width) - Math.max(x, m.x);
  const h = Math.min(rect.y + rect.height, m.y + m.height) - Math.max(rect.y, m.y);
  return Math.max(0, w) * Math.max(0, h);
}

function shareRow(name, color) {
  const row = document.createElement('div');
  row.className = 'share';
  row.style.setProperty('--color', color);
  row.innerHTML =
    '<span class="name"><span class="dot"></span><b></b></span><span class="secondary"></span><span></span>';
  row.querySelector('b').textContent = name;
  $('shares').append(row);
  const segment = document.createElement('span');
  segment.style.setProperty('--color', color);
  $('bar').append(segment);

  let lastPixels, lastTotal;
  return (pixels, total) => {
    if (pixels === lastPixels && (!pixels || total === lastTotal)) return;
    if (pixels !== lastPixels) {
      row.hidden = segment.hidden = !pixels;
      if (pixels) {
        row.children[1].textContent = format(pixels) + ' px';
        segment.style.flexGrow = String(pixels);
      }
    }
    if (pixels) row.children[2].textContent = percent(pixels, total);
    lastPixels = pixels;
    lastTotal = total;
  };
}

function prepareShares() {
  $('bar').replaceChildren();
  $('shares').replaceChildren();
  shares = current.monitors.map((m, i) => shareRow(label(m.id), ink[i]));
  shares.push(shareRow('Off screen', '#e49a43'));
}

function setText(id, value) {
  const el = $(id);
  if (el.textContent !== value) el.textContent = value;
}

function updateVisibility() {
  const total = rect.width * rect.height;
  let before = 0,
    lost = 0;
  current.monitors.forEach((m, i) => {
    const pixels = area(m, rect.x);
    before += pixels;
    if (m.id === target) lost = pixels;
    shares[i](dropped(m) ? 0 : pixels, total);
  });
  const active = detached ? before - lost : before;
  shares.at(-1)(total - active, total);
  const visible = percent(active, total);
  setText('visibility', visible);
  setText('area', format(active) + ' of ' + format(total) + ' px');
  setText(
    'compare',
    detached
      ? percent(before, total) + ' when connected'
      : percent(before - lost, total) + ' without ' + label(target)
  );
  const size = rect.width + 'x' + rect.height;
  if (lastSize !== size) {
    lastSize = size;
    const dimensions = rect.width + ' × ' + rect.height + ' px';
    $('size-name').textContent = dimensions;
    probe.title = dimensions + '. Drag to move. Use the bottom-right corner to resize.';
    $('size').value = presetsBySize.has(size) ? size : '';
  }
  if ($('bounds').open) {
    $('actual').textContent =
      'Desktop position (' + rect.x + ', ' + rect.y + ') px · ' + visible + ' visible';
  }
  probe.setAttribute(
    'aria-label',
    'Test window at (' + rect.x + ', ' + rect.y + '). Move with arrow keys.'
  );
  if ($('sweep').open) updateMarker(active, total, visible);
}

// As X varies, the visible area changes linearly between edge crossings.
// Evaluate the exact breakpoints, including the edges of narrow screens.
function drawSweep() {
  const edges = current.monitors.flatMap(m => [
    m.x - rect.width,
    m.x,
    m.x + m.width - rect.width,
    m.x + m.width,
  ]);
  const xs = [...new Set([...edges, rect.x])].sort((a, b) => a - b);
  const start = xs[0],
    end = xs.at(-1);
  const px = x => (400 * (x - start)) / (end - start);
  const py = (x, skip) => {
    let pixels = 0;
    for (const m of current.monitors) if (m.id !== skip) pixels += area(m, x);
    return 108 - (104 * pixels) / (rect.width * rect.height);
  };
  const path = skip => 'M' + xs.map(x => px(x) + ',' + py(x, skip)).join(' L');
  const before = path(null),
    after = path(target);
  $('graph').innerHTML = `
    <path d="M0 4H400M0 56H400M0 108H400" stroke="#414141" stroke-dasharray="3 4"/>
    <path d="${after} V108 H0Z" fill="#ffffff0e"/>
    <path d="${before}" fill="none" stroke="#959595" stroke-width="1.2" stroke-dasharray="4 4"/>
    <path d="${after}" fill="none" stroke="#e0e0e0" stroke-width="1.5" stroke-linejoin="round"/>
    <g id="cursor"><path d="M0,0V110" stroke="#ebebeb" stroke-opacity=".5"/>
      <circle id="point" r="4.3" stroke="#181818" stroke-width="1.4" fill="#fff"/></g>`;
  $('first').textContent = format(start);
  $('last').textContent = format(end);
  $('legend').textContent = 'Without ' + label(target);
  const scrub = $('scrub');
  scrub.min = start;
  scrub.max = end;
  scrub.value = rect.x;
}

// A sweep changes X only. The profile and axis limits stay fixed until the dialog closes.
function updateMarker(active, total, visible) {
  const scrub = $('scrub');
  const pos = (400 * (rect.x - Number(scrub.min))) / (Number(scrub.max) - Number(scrub.min));
  $('cursor').setAttribute('transform', 'translate(' + pos + ' 0)');
  $('point').setAttribute('cy', 108 - (104 * active) / total);
  $('at').textContent = 'Left edge  ' + format(rect.x) + ' px';
  setText('chart-value', visible + ' visible');
  scrub.setAttribute('aria-valuetext', 'X ' + rect.x + ', ' + visible + ' visible');
}

function position(el, bounds, margin = 0) {
  const { s, x, y } = transform;
  Object.assign(el.style, {
    left: x + s * bounds.x + margin + 'px',
    top: y + s * bounds.y + margin + 'px',
    width: Math.max(1, s * bounds.width - margin * 2) + 'px',
    height: Math.max(1, s * bounds.height - margin * 2) + 'px',
  });
}

function resize() {
  const monitors = current.monitors;
  const left = Math.min(...monitors.map(m => m.x));
  const right = Math.max(...monitors.map(m => m.x + m.width));
  const top = Math.min(...monitors.map(m => m.y));
  const bottom = Math.max(...monitors.map(m => m.y + m.height));
  const w = canvas.clientWidth,
    h = canvas.clientHeight;
  const s = Math.min((w - 14) / (right - left), (h - 26) / (bottom - top));
  transform = { w, h, s, x: (w - s * (left + right)) / 2, y: (h - s * (top + bottom)) / 2 };
  Array.from($('screens').children).forEach((el, i) => {
    const m = monitors[i];
    position(el, m, 3);
    el.classList.toggle('tiny', s * m.width < 48 || s * m.height < 35);
  });
  updateWindow();
}

function updateWindow() {
  position(probe, rect);
  updateVisibility();
}

function selectDisplay(id) {
  target = id;
  render();
}

function render() {
  $('connected').setAttribute('aria-pressed', !detached);
  $('unplug').setAttribute('aria-pressed', detached);
  $('unplug').title = 'Simulate disconnecting ' + label(target);
  $('which').textContent = label(target);
  $('target').value = target;
  const count = current.monitors.length - Number(detached);
  $('count').textContent = count + ' connected';
  $('recover').disabled = count === 0;
  $('screens').replaceChildren();
  $('monitors').replaceChildren();
  current.monitors.forEach((m, i) => {
    const selected = m.id === target;
    const screen = document.createElement('button');
    screen.className =
      'screen' +
      (dropped(m) ? ' disconnected' : selected ? ' selected' : '') +
      (primary(m) ? ' primary' : '');
    screen.title = m.id + ' · ' + m.width + ' × ' + m.height + ' at (' + m.x + ', ' + m.y + ')';
    screen.setAttribute('aria-label', 'Use ' + label(m.id) + ' as the unplug target');
    screen.setAttribute('aria-pressed', selected);
    screen.style.setProperty('--crop', (100 * i) / Math.max(1, current.monitors.length - 1) + '%');
    screen.innerHTML = '<span>' + (i + 1) + '</span>';
    screen.onclick = () => {
      selectDisplay(m.id);
      $('screens').children[i].focus({ preventScroll: true });
    };
    $('screens').append(screen);

    const row = document.createElement('button');
    row.className = 'monitor';
    row.setAttribute('aria-pressed', selected);
    row.title = 'Select ' + label(m.id) + ' as the unplug target';
    row.innerHTML = `<span class="name"><span class="number">${i + 1}</span><b></b><small></small></span>
      <span>${m.width} × ${m.height}</span><span>${m.scale}%</span><span class="radio"></span>`;
    row.querySelector('b').textContent = label(m.id);
    row.querySelector('small').textContent = dropped(m) ? 'Offline' : primary(m) ? 'Primary' : '';
    row.onclick = () => {
      selectDisplay(m.id);
      $('monitors').children[i].focus({ preventScroll: true });
    };
    $('monitors').append(row);
  });
  resize();
}

function move(x, y) {
  const t = transform;
  const clamp = (n, min, max) => Math.round(Math.max(min, Math.min(max, n)));
  const left = clamp(x, -t.x / t.s - rect.width * 0.8, (t.w - t.x) / t.s - rect.width * 0.2);
  const top = clamp(y, -t.y / t.s - rect.height * 0.8, (t.h - t.y) / t.s - rect.height * 0.2);
  if (rect.x === left && rect.y === top) return;
  rect.x = left;
  rect.y = top;
  updateWindow();
}

function applyDrag() {
  frame = null;
  const { start, dx, dy, resizing } = drag;
  if (!resizing) return move(start.x + dx, start.y + dy);
  rect.width = Math.min(8192, Math.max(Math.min(start.width, 160), start.width + dx));
  rect.height = Math.min(8192, Math.max(Math.min(start.height, 100), start.height + dy));
  updateWindow();
}
probe.onpointerdown = e => {
  if (drag || e.button !== 0) return;
  probe.setPointerCapture(e.pointerId);
  drag = {
    id: e.pointerId,
    x: e.clientX,
    y: e.clientY,
    start: { ...rect },
    resizing: e.target.id === 'grip',
  };
};
probe.onpointermove = e => {
  if (e.pointerId !== drag?.id) return;
  drag.dx = Math.round((e.clientX - drag.x) / transform.s);
  drag.dy = Math.round((e.clientY - drag.y) / transform.s);
  if (frame == null) frame = requestAnimationFrame(applyDrag);
};
probe.onlostpointercapture = e => {
  if (e.pointerId !== drag?.id) return;
  if (frame != null) {
    cancelAnimationFrame(frame);
    applyDrag();
  }
  drag = null;
};
probe.onkeydown = e => {
  const delta = { ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0] }[e.key];
  if (!delta) return;
  e.preventDefault();
  const step = e.shiftKey ? 100 : 10;
  move(rect.x + step * delta[0], rect.y + step * delta[1]);
};
$('scrub').oninput = e => {
  rect.x = Number(e.target.value);
  updateWindow();
};
$('chart-open').onclick = () => {
  drawSweep();
  $('sweep').showModal();
  updateVisibility();
  $('scrub').focus();
};
$('chart-close').onclick = () => $('sweep').close();
$('recover').onclick = () => {
  // Keep the window at its original size whenever possible. Break ties by
  // the area already visible, then by the distance it needs to travel.
  const candidates = current.monitors
    .filter(m => !dropped(m))
    .map(m => {
      const width = Math.min(rect.width, m.width),
        height = Math.min(rect.height, m.height);
      const x = Math.max(m.x, Math.min(m.x + m.width - width, rect.x));
      const y = Math.max(m.y, Math.min(m.y + m.height - height, rect.y));
      return {
        box: { x, y, width, height },
        retained: width * height,
        visible: area(m, rect.x),
        distance: Math.hypot(x - rect.x, y - rect.y),
        id: m.id,
      };
    });
  const closest = candidates.sort(
    (a, b) => b.retained - a.retained || b.visible - a.visible || a.distance - b.distance
  )[0];
  if (!closest) return;
  rect = closest.box;
  updateWindow();
  notify('Window fitted to ' + label(closest.id) + '.');
};

function showBounds() {
  $('origin').value = origin.id;
  $('origin-label').textContent = $('origin').selectedOptions[0].textContent;
  for (const key of ['x', 'y']) {
    $(key).min = -65536 - origin[key];
    $(key).max = 65536 - origin[key];
  }
  for (const key of coords) $(key).value = rect[key] - offset(key);
}
$('precision').onclick = () => {
  saved = { ...rect };
  showBounds();
  $('bounds').showModal();
  updateVisibility();
  $('x').focus();
};
$('size').onchange = e => {
  if (e.target.value === 'custom') {
    e.target.value = presetsBySize.has(lastSize) ? lastSize : '';
    $('precision').click();
    $('width').focus();
    return;
  }
  const [width, height] = e.target.value.split('x').map(Number);
  Object.assign(rect, { width, height });
  updateWindow();
};
$('origin').onchange = e => {
  origin = current.monitors.find(m => m.id === e.target.value);
  showBounds();
};
$('coords').oninput = e => {
  if (!coords.includes(e.target.id) || !coords.every(k => $(k).validity.valid)) return;
  for (const k of coords) rect[k] = $(k).valueAsNumber + offset(k);
  updateWindow();
};
$('coords').onsubmit = e => {
  e.preventDefault();
  saved = null;
  $('bounds').close();
};
function restoreBounds() {
  rect = saved;
  saved = null;
  updateWindow();
}
$('cancel-bounds').onclick = () => {
  restoreBounds();
  $('bounds').close();
};
$('bounds').oncancel = restoreBounds;
$('target').onchange = e => selectDisplay(e.target.value);
$('compare').onclick = () => {
  detached = !detached;
  render();
};

function notify(text) {
  const message = $('message');
  message.textContent = text;
  message.hidden = false;
  clearTimeout(toast);
  toast = setTimeout(() => (message.hidden = true), 3200);
}

$('connected').onclick = () => {
  detached = false;
  render();
};
$('unplug').onclick = () => {
  detached = true;
  render();
};
$('reset').onclick = () => {
  centerProbe();
  updateWindow();
};
$('layout').onchange = e => activate(e.target.selectedIndex, null);
$('import').onclick = () => $('file').click();

function validate(layout) {
  if (!layout || Object.keys(layout).some(key => key !== 'name' && key !== 'monitors')) return false;
  const screens = layout.monitors;
  const ids = new Set();
  const int = (value, min, max) => Number.isInteger(value) && value >= min && value <= max;
  if (
    typeof layout.name !== 'string' ||
    !layout.name.trim() ||
    [...layout.name].length > 60 ||
    !Array.isArray(screens) ||
    !int(screens.length, 1, 8)
  )
    return false;
  for (const m of screens) {
    if (!m || Object.keys(m).some(key => !fields.includes(key))) return false;
    if (
      typeof m.id !== 'string' ||
      !/^[a-zA-Z0-9_-]{1,32}$/.test(m.id) ||
      ids.has(m.id) ||
      !int(m.x, -32768, 32767) ||
      !int(m.y, -32768, 32767) ||
      !int(m.width, 320, 8192) ||
      !int(m.height, 320, 8192) ||
      !int(m.scale, 100, 500)
    )
      return false;
    ids.add(m.id);
  }
  const reached = new Set(screens.filter(primary));
  if (reached.size !== 1) return false;
  for (const a of reached)
    for (const b of screens) {
      if (a === b) continue;
      const w = Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x);
      const h = Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y);
      if (w > 0 && h > 0) return false;
      if ((w === 0 && h > 0) || (w > 0 && h === 0)) reached.add(b);
    }
  return reached.size === screens.length;
}
$('file').onchange = async e => {
  const file = e.target.files[0];
  e.target.value = '';
  if (!file) return;
  try {
    if (file.size > 65536) throw Error();
    const layout = JSON.parse(await file.text());
    if (!validate(layout)) throw Error();
    addLayout(layout);
  } catch {
    notify('Select a valid DisplayLab layout JSON file.');
  }
};
$('export').onclick = () => {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(
    new Blob([JSON.stringify(current, null, 2) + '\n'], { type: 'application/json' })
  );
  link.download = 'displaylab-layout.json';
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
};
$('copy').onclick = async () => {
  const call = { name: 'preview_layout', arguments: { layout: current, unplug: target, window: rect } };
  const text = JSON.stringify(call, null, 2);
  try {
    await navigator.clipboard.writeText(text);
    notify('Copied the layout and test window for preview_layout.');
  } catch {
    window.prompt('Copy the MCP tool call', text);
  }
};
function addLayout(layout) {
  choices.push(layout);
  $('layout').add(new Option(layout.name));
  activate(choices.length - 1, null);
}
const fields = ['id', 'x', 'y', 'width', 'height', 'scale'];
function readRows() {
  return Array.from($('rows').rows, row =>
    Object.fromEntries(
      fields.map((key, i) => {
        const input = row.cells[i].firstChild;
        return [key, i === 0 ? input.value : input.valueAsNumber];
      })
    )
  );
}
function addRow(m) {
  const row = $('rows').insertRow();
  for (const key of fields) {
    const input = document.createElement('input');
    input.required = true;
    input.setAttribute('aria-label', key);
    if (key === 'id') input.pattern = '[a-zA-Z0-9_\\-]{1,32}';
    else {
      input.type = 'number';
      const position = key === 'x' || key === 'y';
      input.min = position ? -32768 : key === 'scale' ? 100 : 320;
      input.max = position ? 32767 : key === 'scale' ? 500 : 8192;
    }
    input.value = m[key];
    row.insertCell().append(input);
  }
  const remove = document.createElement('button');
  remove.type = 'button';
  remove.innerText = '×';
  remove.setAttribute('aria-label', 'Remove display');
  remove.onclick = () => {
    row.remove();
    $('add').disabled = false;
  };
  row.insertCell().append(remove);
  $('add').disabled = $('rows').rows.length >= 8;
}
$('edit').onclick = () => {
  $('name').value = current.name;
  $('rows').replaceChildren();
  $('issue').textContent = '';
  current.monitors.forEach(addRow);
  $('editor').showModal();
};
$('cancel').onclick = () => $('editor').close();
$('add').onclick = () => {
  const rows = readRows();
  const east = rows.sort((a, b) => b.x + b.width - (a.x + a.width))[0];
  let n = 1;
  while (rows.some(m => m.id === 'display-' + n)) n++;
  addRow({
    id: 'display-' + n,
    x: east ? east.x + east.width : 0,
    y: east ? east.y : 0,
    width: 1920,
    height: 1080,
    scale: 100,
  });
};
$('form').onsubmit = e => {
  e.preventDefault();
  const layout = { name: $('name').value.trim(), monitors: readRows() };
  if (!validate(layout)) {
    $('issue').textContent = 'Check for duplicate IDs, gaps or overlaps. Place one display at (0, 0).';
    return;
  }
  $('editor').close();
  addLayout(layout);
};
choices.forEach(layout => $('layout').add(new Option(layout.name)));
activate(0, unplug);
new ResizeObserver(resize).observe(canvas);
