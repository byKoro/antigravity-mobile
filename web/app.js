let currentConversationId = null;
let currentModel = localStorage.getItem('agy_model') || 'gemini-3.8-flash-medium';
let deferredInstallPrompt = null;
let currentAttachments = [];
let sheetSelectedItems = new Map();
let isGenerating = false;

let currentAlbum = 'all';
let galleryOffset = 0;
let galleryHasMore = false;
let isGalleryLoading = false;

let currentBrowseDir = '/storage/emulated/0';
let cameraStream = null;
let cameraFacingMode = 'environment';
let capturedDataUrl = null;

const ICONS = {
  file: `<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/></svg>`,
  folder: `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>`,
  upDir: `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polyline points="15 18 9 12 15 6"/></svg>`,
  check: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.75"><polyline points="20 6 9 17 4 12"/></svg>`,
  close: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>`,
  video: `<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polygon points="5 3 19 12 5 21 5 3"/></svg>`,
  camera: `<svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z"/><circle cx="12" cy="13" r="4"/></svg>`,
  plus: `<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.25"><line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/></svg>`,
  term: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>`,
  edit: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 20h9"/><path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z"/></svg>`,
  search: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>`,
  think: `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="2"/></svg>`
};

function toolIconAndLabel(rawName) {
  const n = String(rawName || '').toLowerCase();
  if (n.includes('command') || n.includes('bash')) return { icon: ICONS.term, label: 'exec' };
  if (n.includes('write') || n.includes('edit') || n.includes('replace') || n.includes('sed')) return { icon: ICONS.edit, label: 'edit' };
  if (n.includes('read') || n.includes('view') || n.includes('list')) return { icon: ICONS.file, label: 'read' };
  if (n.includes('search') || n.includes('grep') || n.includes('find')) return { icon: ICONS.search, label: 'find' };
  return { icon: ICONS.term, label: n.replace(/_/g, ' ').slice(0, 10) || 'tool' };
}

function shortModelName(name) {
  return String(name || '')
    .replace(/^Gemini\s+/i, '')
    .replace(/^Claude\s+/i, '')
    .replace(/\(Medium\)/i, '· M')
    .replace(/\(High\)/i, '· H')
    .replace(/\(Low\)/i, '· L');
}

// DOM References
const menuBtn = document.getElementById('menuBtn');
const closeDrawerBtn = document.getElementById('closeDrawerBtn');
const sessionsDrawer = document.getElementById('sessionsDrawer');
const drawerOverlay = document.getElementById('drawerOverlay');
const sessionsList = document.getElementById('sessionsList');
const newChatBtn = document.getElementById('newChatBtn');
const drawerNewChatBtn = document.getElementById('drawerNewChatBtn');

const modelSelect = document.getElementById('modelSelect');
const adbBtn = document.getElementById('adbBtn');
const adbDot = document.getElementById('adbDot');
const adbDrawer = document.getElementById('adbDrawer');
const closeAdbBtn = document.getElementById('closeAdbBtn');
const refreshAdbBtn = document.getElementById('refreshAdbBtn');
const adbDeviceTitle = document.getElementById('adbDeviceTitle');
const adbStatusBadge = document.getElementById('adbStatusBadge');
const shizukuBadge = document.getElementById('shizukuBadge');
const shizukuAuthBtn = document.getElementById('shizukuAuthBtn');
const storageBadge = document.getElementById('storageBadge');
const storageAuthBtn = document.getElementById('storageAuthBtn');
const adbScreenshotBtn = document.getElementById('adbScreenshotBtn');
const adbBatteryBtn = document.getElementById('adbBatteryBtn');
const adbAppsBtn = document.getElementById('adbAppsBtn');
const adbShellInput = document.getElementById('adbShellInput');
const adbShellRunBtn = document.getElementById('adbShellRunBtn');
const adbOutputLog = document.getElementById('adbOutputLog');

const artifactsBtn = document.getElementById('artifactsBtn');
const artifactsBadge = document.getElementById('artifactsBadge');
const artifactsDrawer = document.getElementById('artifactsDrawer');
const closeArtifactsBtn = document.getElementById('closeArtifactsBtn');
const artifactsFileList = document.getElementById('artifactsFileList');
const artifactsViewer = document.getElementById('artifactsViewer');

const mediaSheet = document.getElementById('mediaSheet');
const closeSheetBtn = document.getElementById('closeSheetBtn');
const albumFilterBar = document.getElementById('albumFilterBar');
const dirFilterBar = document.getElementById('dirFilterBar');
const galleryGrid = document.getElementById('galleryGrid');
const filesList = document.getElementById('filesList');
const currentDirBar = document.getElementById('currentDirBar');
const sheetSelectedCount = document.getElementById('sheetSelectedCount');
const confirmSheetSelectionBtn = document.getElementById('confirmSheetSelectionBtn');

const nativeCameraInput = document.getElementById('nativeCameraInput');
const openHardwareCameraBtn = document.getElementById('openHardwareCameraBtn');
const hwCamShortcutBtn = document.getElementById('hwCamShortcutBtn');
const cameraVideo = document.getElementById('cameraVideo');
const cameraCanvas = document.getElementById('cameraCanvas');
const cameraPreviewImg = document.getElementById('cameraPreviewImg');
const cameraFallbackMsg = document.getElementById('cameraFallbackMsg');
const cameraLiveControls = document.getElementById('cameraLiveControls');
const cameraReviewControls = document.getElementById('cameraReviewControls');
const flipCameraBtn = document.getElementById('flipCameraBtn');
const shutterBtn = document.getElementById('shutterBtn');
const retakePhotoBtn = document.getElementById('retakePhotoBtn');
const confirmPhotoBtn = document.getElementById('confirmPhotoBtn');

const messagesContainer = document.getElementById('messagesContainer');
const welcomeScreen = document.getElementById('welcomeScreen');
const chatForm = document.getElementById('chatForm');
const promptInput = document.getElementById('promptInput');
const sendBtn = document.getElementById('sendBtn');
const attachBtn = document.getElementById('attachBtn');
const cameraQuickBtn = document.getElementById('cameraQuickBtn');
const attachmentsPreview = document.getElementById('attachmentsPreview');
const agentStatus = document.getElementById('agentStatus');

const pwaBanner = document.getElementById('pwaBanner');
const pwaInstallBtn = document.getElementById('pwaInstallBtn');
const pwaDismissBtn = document.getElementById('pwaDismissBtn');

if ('serviceWorker' in navigator && window.AdbBridge) {
  // APK nativo: Service Worker desativado (causava ERR_FAILED ao reabrir o app)
  navigator.serviceWorker.getRegistrations().then(regs => regs.forEach(r => r.unregister())).catch(() => {});
  if ('caches' in window) {
    caches.keys().then(keys => keys.forEach(k => caches.delete(k))).catch(() => {});
  }
} else if ('serviceWorker' in navigator) {
  if ('caches' in window) {
    caches.keys().then(keys => keys.forEach(k => caches.delete(k))).catch(() => {});
  }
  navigator.serviceWorker.register('/sw.js?v=11').then(reg => reg.update()).catch(() => {});
  navigator.serviceWorker.addEventListener('message', (ev) => {
    if (ev.data && ev.data.type === 'adb_updated') {
      if (ev.data.data && ev.data.data.output) {
        adbOutputLog.textContent = ev.data.data.output;
      }
      loadAdbStatus();
    }
  });
}

window.addEventListener('beforeinstallprompt', (e) => {
  e.preventDefault();
  deferredInstallPrompt = e;
  pwaBanner.classList.remove('hidden');
});

pwaInstallBtn.addEventListener('click', async () => {
  if (deferredInstallPrompt) {
    deferredInstallPrompt.prompt();
    await deferredInstallPrompt.userChoice;
    deferredInstallPrompt = null;
    pwaBanner.classList.add('hidden');
  }
});

pwaDismissBtn.addEventListener('click', () => pwaBanner.classList.add('hidden'));

if (window.marked) {
  marked.setOptions({ breaks: true, gfm: true });
}

function closeAllPanels() {
  sessionsDrawer.classList.remove('open');
  artifactsDrawer.classList.remove('open');
  adbDrawer.classList.remove('open');
  mediaSheet.classList.remove('open');
  drawerOverlay.classList.add('hidden');
  stopCameraStream();
}

menuBtn.addEventListener('click', () => {
  closeAllPanels();
  loadSessions();
  sessionsDrawer.classList.add('open');
  drawerOverlay.classList.remove('hidden');
});

adbBtn.addEventListener('click', () => {
  closeAllPanels();
  loadAdbStatus();
  adbDrawer.classList.add('open');
  drawerOverlay.classList.remove('hidden');
});

closeDrawerBtn.addEventListener('click', closeAllPanels);
closeArtifactsBtn.addEventListener('click', closeAllPanels);
closeAdbBtn.addEventListener('click', closeAllPanels);
closeSheetBtn.addEventListener('click', closeAllPanels);
drawerOverlay.addEventListener('click', closeAllPanels);

artifactsBtn.addEventListener('click', () => {
  if (!currentConversationId) return;
  closeAllPanels();
  loadArtifacts(currentConversationId);
  artifactsDrawer.classList.add('open');
  drawerOverlay.classList.remove('hidden');
});

function openMediaSheet(tabName = 'gallery') {
  closeAllPanels();
  sheetSelectedItems.clear();
  updateSheetFooter();
  mediaSheet.classList.add('open');
  drawerOverlay.classList.remove('hidden');
  switchSheetTab(tabName);
}

attachBtn.addEventListener('click', () => openMediaSheet('gallery'));

// Tapping the Camera icon in the input bar opens camera directly
cameraQuickBtn.addEventListener('click', () => {
  if (navigator.mediaDevices && navigator.mediaDevices.getUserMedia) {
    openMediaSheet('camera');
  } else {
    triggerHardwareCamera();
  }
});

document.querySelectorAll('.sheet-tab').forEach(btn => {
  btn.addEventListener('click', () => switchSheetTab(btn.dataset.tab));
});

function switchSheetTab(tabName) {
  document.querySelectorAll('.sheet-tab').forEach(b => {
    b.classList.toggle('active', b.dataset.tab === tabName);
  });
  document.getElementById('tabGallery').classList.toggle('active', tabName === 'gallery');
  document.getElementById('tabCamera').classList.toggle('active', tabName === 'camera');
  document.getElementById('tabFiles').classList.toggle('active', tabName === 'files');

  albumFilterBar.classList.toggle('hidden', tabName !== 'gallery');
  dirFilterBar.classList.toggle('hidden', tabName !== 'files');

  if (tabName === 'camera') {
    startCameraStream();
  } else {
    stopCameraStream();
  }

  if (tabName === 'gallery') {
    loadGallery(currentAlbum, true);
  } else if (tabName === 'files') {
    loadFileBrowser(currentBrowseDir);
  }
}

document.querySelectorAll('.album-chip').forEach(chip => {
  chip.addEventListener('click', () => {
    document.querySelectorAll('.album-chip').forEach(c => c.classList.remove('active'));
    chip.classList.add('active');
    currentAlbum = chip.dataset.album;
    loadGallery(currentAlbum, true);
  });
});

galleryGrid.addEventListener('scroll', () => {
  if (isGalleryLoading || !galleryHasMore) return;
  const { scrollTop, scrollHeight, clientHeight } = galleryGrid;
  if (scrollTop > 100 && scrollTop + clientHeight >= scrollHeight - 100) {
    loadGallery(currentAlbum, false);
  }
});

function renderGalleryTilesHtml(items) {
  return items.map(item => {
    const isSelected = sheetSelectedItems.has(item.path);
    const safePath = escapeAttr(item.path);
    const safeName = escapeAttr(item.name);
    const safeUrl = escapeAttr(item.url);
    const safeThumb = escapeAttr(item.thumbUrl || item.url);
    const sizeMb = (item.size / (1024 * 1024)).toFixed(1) + 'M';

    const mediaEl = item.isVideo
      ? `<div class="gallery-video-card">
           ${ICONS.video}
           <span class="vid-size">${sizeMb}</span>
         </div>`
      : `<img src="${safeThumb}" width="115" height="115" decoding="async" loading="lazy" alt="">`;

    return `
      <div class="gallery-tile ${isSelected ? 'selected' : ''}" data-path="${safePath}" data-name="${safeName}" data-url="${safeUrl}" data-thumb="${safeThumb}" data-type="${item.type}" onclick="toggleGalleryTile(this)">
        ${mediaEl}
        <div class="tile-check">${ICONS.check}</div>
      </div>
    `;
  }).join('');
}

async function loadGallery(album, reset = true) {
  if (isGalleryLoading) return;
  isGalleryLoading = true;

  const existingBtn = document.getElementById('galleryLoadMoreBtn');
  if (existingBtn) existingBtn.remove();

  if (reset) {
    galleryOffset = 0;
    galleryHasMore = false;
    galleryGrid.scrollTop = 0;
    galleryGrid.innerHTML = `
      <div class="gallery-tile gallery-camera-tile" onclick="openCameraFromTile()" title="Câmera">
        ${ICONS.camera}
      </div>
    `;
  }

  try {
    const pageSize = reset ? 17 : 18;
    const res = await fetch(`/api/gallery?album=${encodeURIComponent(album)}&offset=${galleryOffset}&limit=${pageSize}`);
    const data = await res.json();
    const items = data.items || [];
    galleryHasMore = Boolean(data.hasMore);
    galleryOffset += items.length;

    galleryGrid.insertAdjacentHTML('beforeend', renderGalleryTilesHtml(items));

    if (galleryHasMore) {
      galleryGrid.insertAdjacentHTML(
        'beforeend',
        `<button type="button" id="galleryLoadMoreBtn" class="gallery-load-more" onclick="loadGallery('${escapeAttr(album)}', false)" title="Carregar mais">${ICONS.plus}</button>`
      );
    }
  } catch (e) {
  } finally {
    isGalleryLoading = false;
  }
}

window.loadGallery = loadGallery;
window.switchSheetTab = switchSheetTab;
window.openCameraFromTile = function() {
  switchSheetTab('camera');
};

window.toggleGalleryTile = function(el) {
  const fPath = el.dataset.path;
  if (sheetSelectedItems.has(fPath)) {
    sheetSelectedItems.delete(fPath);
    el.classList.remove('selected');
  } else {
    sheetSelectedItems.set(fPath, {
      originalName: el.dataset.name,
      path: fPath,
      url: el.dataset.url,
      thumbUrl: el.dataset.thumb,
      type: el.dataset.type
    });
    el.classList.add('selected');
  }
  updateSheetFooter();
};

function updateSheetFooter() {
  const count = sheetSelectedItems.size;
  if (count > 0) {
    sheetSelectedCount.textContent = count;
    confirmSheetSelectionBtn.classList.remove('hidden');
  } else {
    confirmSheetSelectionBtn.classList.add('hidden');
  }
}

confirmSheetSelectionBtn.addEventListener('click', () => {
  for (const item of sheetSelectedItems.values()) {
    if (!currentAttachments.some(a => a.path === item.path)) {
      currentAttachments.push(item);
    }
  }
  sheetSelectedItems.clear();
  renderAttachmentsPreview();
  closeAllPanels();
});

// Dual-Mode Camera: WebRTC Live Stream + Native Android Camera Capture Fallback
function triggerHardwareCamera() {
  nativeCameraInput.setAttribute('capture', cameraFacingMode);
  nativeCameraInput.value = '';
  nativeCameraInput.click();
}

openHardwareCameraBtn.addEventListener('click', triggerHardwareCamera);
hwCamShortcutBtn.addEventListener('click', triggerHardwareCamera);

nativeCameraInput.addEventListener('change', (e) => {
  const file = e.target.files && e.target.files[0];
  if (!file) return;

  const reader = new FileReader();
  reader.onload = (ev) => {
    const img = new Image();
    img.onload = async () => {
      const maxDim = 1600;
      let w = img.width;
      let h = img.height;
      if (w > maxDim || h > maxDim) {
        if (w > h) { h = Math.round((h * maxDim) / w); w = maxDim; }
        else { w = Math.round((w * maxDim) / h); h = maxDim; }
      }
      cameraCanvas.width = w;
      cameraCanvas.height = h;
      const ctx = cameraCanvas.getContext('2d');
      ctx.drawImage(img, 0, 0, w, h);
      const dataUrl = cameraCanvas.toDataURL('image/jpeg', 0.88);
      await saveCapturedDataUrl(dataUrl);
    };
    img.src = ev.target.result;
  };
  reader.readAsDataURL(file);
});

async function saveCapturedDataUrl(dataUrl) {
  try {
    const res = await fetch('/api/camera-capture', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ imageBase64: dataUrl })
    });
    const data = await res.json();
    if (data.file) {
      currentAttachments.push(data.file);
      renderAttachmentsPreview();
      closeAllPanels();
    }
  } catch (err) {}
}

async function startCameraStream() {
  capturedDataUrl = null;
  cameraPreviewImg.classList.add('hidden');
  cameraVideo.classList.remove('hidden');
  cameraLiveControls.classList.remove('hidden');
  cameraReviewControls.classList.add('hidden');
  cameraFallbackMsg.classList.add('hidden');

  stopCameraStream();

  if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
    cameraFallbackMsg.classList.remove('hidden');
    cameraLiveControls.classList.add('hidden');
    triggerHardwareCamera();
    return;
  }

  try {
    cameraStream = await navigator.mediaDevices.getUserMedia({
      video: { facingMode: cameraFacingMode, width: { ideal: 1280 }, height: { ideal: 720 } },
      audio: false
    });
    cameraVideo.srcObject = cameraStream;
  } catch (err) {
    cameraFallbackMsg.classList.remove('hidden');
    cameraLiveControls.classList.add('hidden');
    // Immediately invoke native Android camera viewfinder when WebRTC is blocked
    triggerHardwareCamera();
  }
}

function stopCameraStream() {
  if (cameraStream) {
    cameraStream.getTracks().forEach(t => t.stop());
    cameraStream = null;
  }
  if (cameraVideo) {
    cameraVideo.srcObject = null;
  }
}

flipCameraBtn.addEventListener('click', () => {
  cameraFacingMode = cameraFacingMode === 'environment' ? 'user' : 'environment';
  startCameraStream();
});

shutterBtn.addEventListener('click', () => {
  if (!cameraStream) {
    triggerHardwareCamera();
    return;
  }
  const w = cameraVideo.videoWidth || 1280;
  const h = cameraVideo.videoHeight || 720;
  cameraCanvas.width = w;
  cameraCanvas.height = h;
  const ctx = cameraCanvas.getContext('2d');
  ctx.drawImage(cameraVideo, 0, 0, w, h);
  capturedDataUrl = cameraCanvas.toDataURL('image/jpeg', 0.88);

  cameraPreviewImg.src = capturedDataUrl;
  cameraPreviewImg.classList.remove('hidden');
  cameraVideo.classList.add('hidden');
  cameraLiveControls.classList.add('hidden');
  cameraReviewControls.classList.remove('hidden');
});

retakePhotoBtn.addEventListener('click', () => {
  capturedDataUrl = null;
  cameraPreviewImg.classList.add('hidden');
  cameraVideo.classList.remove('hidden');
  cameraLiveControls.classList.remove('hidden');
  cameraReviewControls.classList.add('hidden');
});

confirmPhotoBtn.addEventListener('click', async () => {
  if (!capturedDataUrl) return;
  confirmPhotoBtn.disabled = true;
  await saveCapturedDataUrl(capturedDataUrl);
  confirmPhotoBtn.disabled = false;
});

// In-App File Browser
document.querySelectorAll('.dir-shortcut').forEach(btn => {
  btn.addEventListener('click', () => {
    document.querySelectorAll('.dir-shortcut').forEach(b => b.classList.remove('active'));
    btn.classList.add('active');
    currentBrowseDir = btn.dataset.dir;
    loadFileBrowser(currentBrowseDir);
  });
});

async function loadFileBrowser(dirPath) {
  currentBrowseDir = dirPath;
  currentDirBar.textContent = dirPath;
  filesList.innerHTML = '';

  try {
    const res = await fetch(`/api/browse?dir=${encodeURIComponent(dirPath)}`);
    const data = await res.json();
    currentDirBar.textContent = data.currentDir;

    let html = '';
    if (data.parentDir) {
      html += `
        <div class="file-row" onclick="loadFileBrowser('${escapeAttr(data.parentDir)}')">
          <div class="file-icon">${ICONS.upDir}</div>
          <div class="file-name">..</div>
        </div>
      `;
    }

    for (const item of (data.items || [])) {
      const safePath = escapeAttr(item.path);
      const safeName = escapeAttr(item.name);
      if (item.isDir) {
        html += `
          <div class="file-row" onclick="loadFileBrowser('${safePath}')">
            <div class="file-icon">${ICONS.folder}</div>
            <div class="file-name">${escapeHtml(item.name)}</div>
          </div>
        `;
      } else {
        const isSelected = sheetSelectedItems.has(item.path);
        const sizeStr = item.size > 1048576
          ? (item.size / 1048576).toFixed(1) + 'M'
          : Math.max(1, Math.round(item.size / 1024)) + 'K';
        const safeUrl = escapeAttr(item.url);
        const safeThumb = escapeAttr(item.thumbUrl || item.url);
        const typeStr = item.isVideo ? 'video' : (item.isImage ? 'image' : 'file');
        html += `
          <div class="file-row ${isSelected ? 'selected' : ''}" data-path="${safePath}" data-name="${safeName}" data-url="${safeUrl}" data-thumb="${safeThumb}" data-type="${typeStr}" onclick="toggleFileRow(this)">
            <div class="file-icon">${ICONS.file}</div>
            <div class="file-name">${escapeHtml(item.name)}</div>
            <div class="file-sub">${sizeStr}</div>
            <div class="file-icon">${isSelected ? ICONS.check : ''}</div>
          </div>
        `;
      }
    }

    filesList.innerHTML = html;
  } catch (e) {}
}

window.loadFileBrowser = loadFileBrowser;

window.toggleFileRow = function(el) {
  const fPath = el.dataset.path;
  if (sheetSelectedItems.has(fPath)) {
    sheetSelectedItems.delete(fPath);
    el.classList.remove('selected');
    el.lastElementChild.innerHTML = '';
  } else {
    sheetSelectedItems.set(fPath, {
      originalName: el.dataset.name,
      path: fPath,
      url: el.dataset.url,
      thumbUrl: el.dataset.thumb,
      type: el.dataset.type
    });
    el.classList.add('selected');
    el.lastElementChild.innerHTML = ICONS.check;
  }
  updateSheetFooter();
};

function renderAttachmentsPreview() {
  if (currentAttachments.length === 0) {
    attachmentsPreview.classList.add('hidden');
    attachmentsPreview.innerHTML = '';
    return;
  }
  attachmentsPreview.classList.remove('hidden');
  attachmentsPreview.innerHTML = currentAttachments.map((f, i) => {
    const isImg = f.type === 'image' || (f.originalName && f.originalName.match(/\.(png|jpg|jpeg|gif|webp|svg)$/i));
    const thumbSrc = f.thumbUrl || f.url;
    const thumb = isImg
      ? `<img src="${escapeAttr(thumbSrc)}" decoding="async" class="attachment-thumb" alt="">`
      : `<span class="file-icon" style="padding-left:4px;">${ICONS.file}</span>`;
    return `
      <div class="attachment-chip">
        ${thumb}
        <span>${escapeHtml(f.originalName)}</span>
        <button type="button" class="attachment-remove" onclick="removeAttachment(${i})" aria-label="Remover">${ICONS.close}</button>
      </div>
    `;
  }).join('');
}

window.removeAttachment = function(index) {
  currentAttachments.splice(index, 1);
  renderAttachmentsPreview();
};

promptInput.addEventListener('input', () => {
  promptInput.style.height = 'auto';
  promptInput.style.height = Math.min(promptInput.scrollHeight, 100) + 'px';
});

promptInput.addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && !e.shiftKey) {
    e.preventDefault();
    chatForm.dispatchEvent(new Event('submit'));
  }
});

async function triggerQuickAction(target) {
  const action = target.dataset.action;
  const prompt = target.dataset.prompt;

  if (action === 'screen_look') {
    promptInput.value = 'O que tem nesta tela? Analise o conteúdo visível na captura e sugira o que posso fazer.';
    try {
      const res = await fetch('/api/adb/action', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ action: 'screenshot' })
      });
      const data = await res.json();
      if (data.ok && data.file) {
        currentAttachments.push(data.file);
        renderAttachmentsPreview();
      }
    } catch (e) {
      console.warn('Screenshot error:', e);
    }
    chatForm.dispatchEvent(new Event('submit', { cancelable: true }));
  } else if (prompt) {
    promptInput.value = prompt;
    promptInput.dispatchEvent(new Event('input'));
    chatForm.dispatchEvent(new Event('submit', { cancelable: true }));
  }
}

document.querySelectorAll('.quick-prompt-btn, .action-chip').forEach(btn => {
  btn.addEventListener('click', () => triggerQuickAction(btn));
});

async function loadModels() {
  try {
    const res = await fetch('/api/models');
    const models = await res.json();
    modelSelect.innerHTML = models.map(m => `
      <option value="${escapeAttr(m.id)}" ${m.id === currentModel ? 'selected' : ''}>${escapeHtml(shortModelName(m.name))}</option>
    `).join('');
    if (modelSelect.value) currentModel = modelSelect.value;
  } catch (e) {
    modelSelect.innerHTML = `<option value="gemini-3.8-flash-medium">3.8 Flash · M</option>`;
  }
}

modelSelect.addEventListener('change', () => {
  currentModel = modelSelect.value;
  localStorage.setItem('agy_model', currentModel);
});

async function loadSessions() {
  try {
    const res = await fetch('/api/sessions');
    const sessions = await res.json();
    if (sessions.length === 0) {
      sessionsList.innerHTML = '';
      return;
    }

    sessionsList.innerHTML = sessions.map(s => {
      const active = s.id === currentConversationId ? 'active' : '';
      const date = new Date(s.updatedAt).toLocaleDateString('pt-BR', { day: '2-digit', month: '2-digit' });
      return `
        <div class="session-item ${active}" onclick="selectSession('${escapeAttr(s.id)}')">
          <div class="session-title">${escapeHtml(s.title)}</div>
          <div class="session-meta">${date}</div>
        </div>
      `;
    }).join('');
  } catch (e) {}
}

window.selectSession = async function(id) {
  closeAllPanels();
  currentConversationId = id;
  showStatus();

  try {
    const res = await fetch(`/api/sessions/${id}`);
    const data = await res.json();

    welcomeScreen.classList.add('hidden');
    messagesContainer.innerHTML = '';

    const artCount = data.artifacts ? data.artifacts.length : 0;
    if (artCount > 0) {
      artifactsBadge.textContent = artCount;
      artifactsBadge.classList.remove('hidden');
    } else {
      artifactsBadge.classList.add('hidden');
    }

    if (data.messages && data.messages.length > 0) {
      for (const msg of data.messages) {
        appendMessage(msg.role, msg.content, {
          attachments: msg.attachments,
          thinking: msg.thinking,
          tool_calls: msg.tool_calls
        });
      }
      scrollToBottom();
    }
    loadSessions();
  } catch (e) {
  } finally {
    hideStatus();
  }
};

function startNewSession() {
  currentConversationId = null;
  welcomeScreen.classList.remove('hidden');
  messagesContainer.innerHTML = '';
  messagesContainer.appendChild(welcomeScreen);
  artifactsBadge.classList.add('hidden');
  closeAllPanels();
  loadSessions();
  promptInput.focus();
}

newChatBtn.addEventListener('click', startNewSession);
drawerNewChatBtn.addEventListener('click', startNewSession);

async function loadArtifacts(conversationId) {
  try {
    const res = await fetch(`/api/sessions/${conversationId}`);
    const data = await res.json();
    const artifacts = data.artifacts || [];

    if (artifacts.length === 0) {
      artifactsFileList.innerHTML = '';
      artifactsViewer.innerHTML = '';
      return;
    }

    artifactsFileList.innerHTML = artifacts.map((art, idx) => `
      <div class="artifact-chip ${idx === 0 ? 'active' : ''}" onclick="viewArtifact('${escapeAttr(conversationId)}', '${escapeAttr(art.name)}', this)">
        ${ICONS.file}
        <span>${escapeHtml(art.name.replace(/\.md$/i, ''))}</span>
      </div>
    `).join('');

    viewArtifact(conversationId, artifacts[0].name, artifactsFileList.firstElementChild);
  } catch (e) {}
}

window.viewArtifact = async function(convId, filename, chipEl) {
  document.querySelectorAll('.artifact-chip').forEach(el => el.classList.remove('active'));
  if (chipEl) chipEl.classList.add('active');

  try {
    const res = await fetch(`/api/sessions/${convId}/artifact?file=${encodeURIComponent(filename)}`);
    const text = await res.text();
    artifactsViewer.innerHTML = `<div class="message-text">${window.marked ? marked.parse(text) : escapeHtml(text)}</div>`;
    if (window.mermaid) {
      try { mermaid.init(undefined, artifactsViewer.querySelectorAll('.language-mermaid, .mermaid')); } catch (err) {}
    }
  } catch (e) {}
};

chatForm.addEventListener('submit', async (e) => {
  e.preventDefault();
  if (isGenerating) return;

  const text = promptInput.value.trim();
  const attachmentsToSend = [...currentAttachments];

  if (!text && attachmentsToSend.length === 0) return;

  welcomeScreen.classList.add('hidden');

  appendMessage('user', text, { attachments: attachmentsToSend });
  promptInput.value = '';
  promptInput.style.height = 'auto';
  currentAttachments = [];
  renderAttachmentsPreview();
  scrollToBottom();

  isGenerating = true;
  sendBtn.disabled = true;
  showStatus();

  const assistantRow = createAssistantMessageRow();
  messagesContainer.appendChild(assistantRow.container);
  scrollToBottom();

  let fullResponse = '';
  let toolsSeen = new Set();

  try {
    const response = await fetch('/api/chat', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        conversationId: currentConversationId,
        model: currentModel,
        message: text,
        attachments: attachmentsToSend
      })
    });

    if (!response.ok) throw new Error(`HTTP ${response.status}`);

    const reader = response.body.getReader();
    const decoder = new TextDecoder();
    let buffer = '';

    while (true) {
      const { value, done } = await reader.read();
      if (done) break;

      buffer += decoder.decode(value, { stream: true });
      const parts = buffer.split('\n\n');
      buffer = parts.pop();

      for (const block of parts) {
        const lines = block.split('\n');
        for (const line of lines) {
          if (!line.startsWith('data: ')) continue;
          const jsonStr = line.slice(6).trim();
          if (!jsonStr) continue;

          try {
            const payload = JSON.parse(jsonStr);

            if (payload.conversation_id && !currentConversationId) {
              currentConversationId = payload.conversation_id;
            }

            if (payload.event === 'step_update' && payload.step_update) {
              const step = payload.step_update;
              if (step.conversation_id && !currentConversationId) {
                currentConversationId = step.conversation_id;
              }

              const st = step.step_type || '';
              if (st === 'agent_response') {
                if (step.text_delta) {
                  fullResponse += step.text_delta;
                  assistantRow.contentEl.innerHTML = window.marked ? marked.parse(fullResponse) : escapeHtml(fullResponse);
                  scrollToBottom();
                }
              } else if (st && st !== 'user_input' && st !== 'system_message') {
                const toolKey = `${step.step_index}_${st}`;
                if (!toolsSeen.has(toolKey)) {
                  toolsSeen.add(toolKey);
                  assistantRow.addToolCall(st);
                  scrollToBottom();
                }
              }
            } else if (payload.event === 'result' && payload.result) {
              if (payload.result.conversation_id && !currentConversationId) {
                currentConversationId = payload.result.conversation_id;
              }
              if (payload.result.response) {
                fullResponse = payload.result.response;
                assistantRow.contentEl.innerHTML = window.marked ? marked.parse(fullResponse) : escapeHtml(fullResponse);
                scrollToBottom();
              }
            } else if (payload.event === 'error') {
              assistantRow.contentEl.innerHTML += `<p style="color:#f87171;">${escapeHtml(payload.message)}</p>`;
            }
          } catch (e) {}
        }
      }
    }
  } catch (err) {
    assistantRow.contentEl.innerHTML = `<span style="color:#f87171;">${escapeHtml(err.message)}</span>`;
  } finally {
    isGenerating = false;
    sendBtn.disabled = false;
    hideStatus();
    loadSessions();

    if (currentConversationId) {
      fetch(`/api/sessions/${currentConversationId}`)
        .then(r => r.json())
        .then(d => {
          const count = d.artifacts ? d.artifacts.length : 0;
          if (count > 0) {
            artifactsBadge.textContent = count;
            artifactsBadge.classList.remove('hidden');
          }
        }).catch(() => {});
    }
  }
});

function appendMessage(role, text, meta = {}) {
  const row = document.createElement('div');
  row.className = `message-row ${role}`;

  let attachmentsHtml = '';
  if (meta.attachments && meta.attachments.length > 0) {
    attachmentsHtml = `<div style="display:flex;gap:5px;flex-wrap:wrap;margin-bottom:6px;">` +
      meta.attachments.map(a => {
        const name = a.originalName || '';
        const isImg = a.type === 'image' || name.match(/\.(png|jpg|jpeg|gif|webp|svg)$/i);
        const isVid = a.type === 'video' || name.match(/\.(mp4|webm|mov|mkv)$/i);
        if (isImg) {
          return `<img src="${escapeAttr(a.thumbUrl || a.url)}" decoding="async" style="max-width:140px;max-height:140px;border-radius:6px;object-fit:cover;border:1px solid var(--border-subtle);" alt="">`;
        } else if (isVid) {
          return `<video src="${escapeAttr(a.url)}" controls preload="metadata" style="max-width:180px;max-height:140px;border-radius:6px;border:1px solid var(--border-subtle);"></video>`;
        }
        return `<span class="attachment-chip">${ICONS.file}<span>${escapeHtml(name)}</span></span>`;
      }).join('') + `</div>`;
  }

  let metaRowHtml = '';
  const pills = [];

  if (meta.thinking) {
    pills.push(`
      <div class="thinking-box">
        <div class="thinking-title" onclick="this.nextElementSibling.classList.toggle('hidden')" title="Raciocínio">
          ${ICONS.think}
        </div>
        <div class="thinking-content hidden">${escapeHtml(meta.thinking)}</div>
      </div>
    `);
  }

  if (meta.tool_calls && meta.tool_calls.length > 0) {
    for (const tc of meta.tool_calls) {
      const info = toolIconAndLabel(tc.name);
      pills.push(`<div class="tool-pill" title="${escapeAttr(tc.name)}">${info.icon}<span>${escapeHtml(info.label)}</span></div>`);
    }
  }

  if (pills.length > 0) {
    metaRowHtml = `<div class="meta-pills-row">${pills.join('')}</div>`;
  }

  const contentHtml = role === 'user'
    ? escapeHtml(text).replace(/\n/g, '<br>')
    : (window.marked ? marked.parse(text || '') : escapeHtml(text || ''));

  row.innerHTML = `
    <div class="message-bubble">
      ${attachmentsHtml}
      ${metaRowHtml}
      <div class="message-text">${contentHtml}</div>
    </div>
  `;

  messagesContainer.appendChild(row);
  scrollToBottom();
}

function createAssistantMessageRow() {
  const container = document.createElement('div');
  container.className = 'message-row assistant';

  const bubble = document.createElement('div');
  bubble.className = 'message-bubble';

  const toolsContainer = document.createElement('div');
  toolsContainer.className = 'meta-pills-row';
  const contentEl = document.createElement('div');
  contentEl.className = 'message-text';

  bubble.appendChild(toolsContainer);
  bubble.appendChild(contentEl);
  container.appendChild(bubble);

  return {
    container,
    contentEl,
    addToolCall: (name) => {
      const info = toolIconAndLabel(name);
      const pill = document.createElement('div');
      pill.className = 'tool-pill';
      pill.innerHTML = `${info.icon}<span>${escapeHtml(info.label)}</span>`;
      toolsContainer.appendChild(pill);
    }
  };
}

function showStatus() {
  agentStatus.classList.remove('hidden');
}

function hideStatus() {
  agentStatus.classList.add('hidden');
}

function scrollToBottom() {
  messagesContainer.scrollTop = messagesContainer.scrollHeight;
}

function escapeHtml(text) {
  const div = document.createElement('div');
  div.textContent = text || '';
  return div.innerHTML;
}

function escapeAttr(text) {
  return String(text || '').replace(/"/g, '&quot;').replace(/'/g, '&#39;');
}

// Minimalist Icon-Driven ADB Integration + Notification Bar Pairing
let adbPollInterval = null;

async function loadAdbStatus() {
  try {
    const res = await fetch('/api/adb/status');
    const data = await res.json();

    if (data.storageRoot) {
      if (currentBrowseDir === '/storage/emulated/0') {
        currentBrowseDir = data.storageRoot;
      }
      const shortcuts = document.querySelectorAll('.dir-shortcut');
      if (shortcuts[0]) shortcuts[0].dataset.dir = data.storageRoot;
      if (shortcuts[1]) shortcuts[1].dataset.dir = `${data.storageRoot}/Download`;
      if (shortcuts[2] && data.homeDir) shortcuts[2].dataset.dir = data.homeDir;
    }

    const brand = data.brand || '';
    const model = data.model || '';
    if (brand || model) {
      adbDeviceTitle.textContent = `${brand} ${model}`.trim();
    } else {
      adbDeviceTitle.textContent = 'Superpoderes';
    }

    if (data.connected) {
      adbDot.classList.add('connected');
      adbStatusBadge.textContent = 'Ativo';
      adbStatusBadge.classList.add('connected');
      const devList = (data.devices || []).map(d => d.serial).join(', ');
      if (!adbOutputLog.textContent) {
        adbOutputLog.textContent = devList;
      }
    } else {
      adbDot.classList.remove('connected');
      adbStatusBadge.textContent = 'Off';
      adbStatusBadge.classList.remove('connected');
    }
    updateSystemPrivilegesStatus();
  } catch (e) {}
}

function updateSystemPrivilegesStatus() {
  if (window.AdbBridge) {
    if (typeof window.AdbBridge.isShizukuRunning === 'function') {
      const running = window.AdbBridge.isShizukuRunning();
      const hasPerm = window.AdbBridge.hasShizukuPermission();
      if (hasPerm) {
        if (shizukuBadge) {
          shizukuBadge.textContent = 'Conectado';
          shizukuBadge.style.background = '#059669';
          shizukuBadge.style.color = '#fff';
        }
        if (shizukuAuthBtn) shizukuAuthBtn.style.display = 'none';
        if (adbStatusBadge) {
          adbStatusBadge.textContent = 'Shizuku';
          adbStatusBadge.classList.add('connected');
        }
        if (adbDot) adbDot.classList.add('connected');
      } else if (running) {
        if (shizukuBadge) {
          shizukuBadge.textContent = 'Requer Permissão';
          shizukuBadge.style.background = '#d97706';
          shizukuBadge.style.color = '#fff';
        }
        if (shizukuAuthBtn) {
          shizukuAuthBtn.style.display = 'block';
          shizukuAuthBtn.textContent = 'Autorizar';
        }
      } else {
        if (shizukuBadge) {
          shizukuBadge.textContent = 'Não iniciado';
          shizukuBadge.style.background = '#27272a';
          shizukuBadge.style.color = '#71717a';
        }
        if (shizukuAuthBtn) {
          shizukuAuthBtn.style.display = 'block';
          shizukuAuthBtn.textContent = 'Abrir Shizuku';
        }
      }
    }

    if (typeof window.AdbBridge.hasStoragePermission === 'function') {
      const hasStorage = window.AdbBridge.hasStoragePermission();
      if (storageBadge) {
        if (hasStorage) {
          storageBadge.textContent = 'Liberado';
          storageBadge.style.background = '#059669';
          storageBadge.style.color = '#fff';
          if (storageAuthBtn) storageAuthBtn.style.display = 'none';
        } else {
          storageBadge.textContent = 'Sem Acesso';
          storageBadge.style.background = '#d97706';
          storageBadge.style.color = '#fff';
          if (storageAuthBtn) {
            storageAuthBtn.style.display = 'block';
            storageAuthBtn.textContent = 'Permitir';
          }
        }
      }
    }
  }
}

if (shizukuAuthBtn) {
  shizukuAuthBtn.addEventListener('click', () => {
    if (window.AdbBridge && typeof window.AdbBridge.requestShizukuPermission === 'function') {
      window.AdbBridge.requestShizukuPermission();
      setTimeout(updateSystemPrivilegesStatus, 800);
    }
  });
}

if (storageAuthBtn) {
  storageAuthBtn.addEventListener('click', () => {
    if (window.AdbBridge && typeof window.AdbBridge.requestStoragePermission === 'function') {
      window.AdbBridge.requestStoragePermission();
      setTimeout(updateSystemPrivilegesStatus, 800);
    }
  });
}

adbBtn.addEventListener('click', () => {
  if (adbPollInterval) clearInterval(adbPollInterval);
  adbPollInterval = setInterval(() => {
    if (adbDrawer.classList.contains('open')) {
      loadAdbStatus();
    } else {
      clearInterval(adbPollInterval);
      adbPollInterval = null;
    }
  }, 1500);
});

refreshAdbBtn.addEventListener('click', loadAdbStatus);

adbScreenshotBtn.addEventListener('click', async () => {
  adbScreenshotBtn.disabled = true;
  adbOutputLog.textContent = '...';
  try {
    const res = await fetch('/api/adb/action', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ action: 'screenshot' })
    });
    const data = await res.json();
    if (data.ok && data.file) {
      currentAttachments.push(data.file);
      renderAttachmentsPreview();
      adbOutputLog.textContent = 'OK';
      closeAllPanels();
    } else {
      adbOutputLog.textContent = data.output || data.error || 'Erro';
    }
  } catch (e) {
    adbOutputLog.textContent = e.message;
  } finally {
    adbScreenshotBtn.disabled = false;
  }
});

adbBatteryBtn.addEventListener('click', async () => {
  adbOutputLog.textContent = '...';
  try {
    const res = await fetch('/api/adb/action', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ action: 'battery' })
    });
    const data = await res.json();
    adbOutputLog.textContent = data.output || data.error || '';
  } catch (e) {
    adbOutputLog.textContent = e.message;
  }
});

adbAppsBtn.addEventListener('click', async () => {
  adbOutputLog.textContent = '...';
  try {
    const res = await fetch('/api/adb/action', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ action: 'apps' })
    });
    const data = await res.json();
    adbOutputLog.textContent = data.output || data.error || '';
  } catch (e) {
    adbOutputLog.textContent = e.message;
  }
});

async function runCustomAdbShell() {
  const command = adbShellInput.value.trim();
  if (!command) return;
  adbShellRunBtn.disabled = true;
  adbOutputLog.textContent = `$ ${command}\n...`;
  try {
    const res = await fetch('/api/adb/action', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ action: 'shell', command })
    });
    const data = await res.json();
    adbOutputLog.textContent = data.output || data.error || '';
  } catch (e) {
    adbOutputLog.textContent = e.message;
  } finally {
    adbShellRunBtn.disabled = false;
  }
}

adbShellRunBtn.addEventListener('click', runCustomAdbShell);
adbShellInput.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') {
    e.preventDefault();
    runCustomAdbShell();
  }
});

loadModels();
loadSessions();
loadAdbStatus();
