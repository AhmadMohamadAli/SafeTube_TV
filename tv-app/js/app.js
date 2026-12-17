(function () {
  "use strict";
  var cfg = window.SAFETUBE_CONFIG || {};
  var API = cfg.API_BASE || "http://192.168.1.25:5055";
  var grid = document.getElementById("grid");
  var status = document.getElementById("status");
  var player = document.getElementById("player");
  var playerStatus = document.getElementById("playerStatus");
  var items = [];
  var focusables = [];
  var focusIndex = 0;
  var isPlayingScreen = false;

  function safeText(value) { return String(value == null ? "" : value); }

  function render(videos) {
    items = Array.isArray(videos) ? videos : [];
    grid.innerHTML = "";
    items.forEach(function (video, index) {
      var button = document.createElement("button");
      button.className = "video focusable";
      button.setAttribute("data-index", String(index));
      var thumb = document.createElement("div");
      thumb.className = "thumb";
      if (video.thumbnail_url) {
        var img = document.createElement("img");
        img.src = video.thumbnail_url;
        img.alt = "";
        img.onerror = function () { thumb.textContent = "▶"; };
        thumb.appendChild(img);
      } else {
        thumb.textContent = "▶";
      }
      var title = document.createElement("div");
      title.className = "vtitle";
      title.textContent = safeText(video.title || "Untitled video");
      var desc = document.createElement("p");
      desc.className = "desc";
      desc.textContent = safeText(video.description || video.duration_label || "");
      button.appendChild(thumb);
      button.appendChild(title);
      button.appendChild(desc);
      button.addEventListener("click", function () { startPlayback(video); });
      grid.appendChild(button);
    });
    refreshFocus();
  }

  function refreshFocus() {
    focusables = Array.prototype.slice.call(document.querySelectorAll("button.focusable"))
      .filter(function (el) { return el.offsetParent !== null; });
    if (focusables.length) {
      focusIndex = Math.max(0, Math.min(focusIndex, focusables.length - 1));
      focusables[focusIndex].focus();
    }
  }

  function load() {
    var xhr = new XMLHttpRequest();
    xhr.open("GET", API + "/api/videos", true);
    xhr.timeout = 7000;
    xhr.setRequestHeader("Accept", "application/json");
    xhr.onload = function () {
      if (xhr.status < 200 || xhr.status >= 300) {
        status.textContent = "Server error " + xhr.status;
        render([]);
        return;
      }
      try {
        var payload = JSON.parse(xhr.responseText);
        render(payload.videos || []);
        status.textContent = items.length + " videos";
      } catch (e) {
        status.textContent = "Invalid server response";
      }
    };
    xhr.onerror = xhr.ontimeout = function () {
      status.textContent = "Cannot reach server — check LAN address and Docker";
      render([]);
    };
    xhr.send();
  }

  function startPlayback(video) {
    var url = safeText(video.playback_url);
    player.classList.remove("hidden");
    isPlayingScreen = true;
    document.getElementById("playingTitle").textContent = safeText(video.title || "Video");
    if (!url || url.indexOf("example.invalid") !== -1) {
      playerStatus.textContent = "This is a placeholder. Add a licensed media stream URL in the server library.";
      document.getElementById("back").focus();
      return;
    }
    if (!window.webapis || !webapis.avplay) {
      playerStatus.textContent = "Samsung AVPlay API is not available. Test on a supported Samsung TV.";
      document.getElementById("back").focus();
      return;
    }
    try {
      webapis.avplay.open(url);
      webapis.avplay.setDisplayRect(0, 72, window.innerWidth, window.innerHeight - 72);
      webapis.avplay.prepareAsync(function () {
        playerStatus.textContent = "";
        webapis.avplay.play();
      }, function (error) {
        playerStatus.textContent = "AVPlay error: " + safeText(error && error.message ? error.message : error);
      });
    } catch (error) {
      playerStatus.textContent = "Could not start playback: " + safeText(error.message);
    }
    document.getElementById("back").focus();
  }

  function stopPlayback() {
    try { if (window.webapis && webapis.avplay) webapis.avplay.stop(); } catch (e) {}
    try { if (window.webapis && webapis.avplay) webapis.avplay.close(); } catch (e) {}
    player.classList.add("hidden");
    isPlayingScreen = false;
    refreshFocus();
  }

  function move(key) {
    if (!focusables.length) refreshFocus();
    if (!focusables.length) return;
    var current = focusables[focusIndex];
    var a = current.getBoundingClientRect();
    var vectors = {ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]};
    var vector = vectors[key], best = null, bestScore = Infinity;
    if (!vector) return;
    focusables.forEach(function (el, i) {
      if (i === focusIndex) return;
      var b = el.getBoundingClientRect();
      var dx = b.left + b.width/2 - (a.left + a.width/2);
      var dy = b.top + b.height/2 - (a.top + a.height/2);
      var forward = dx*vector[0] + dy*vector[1];
      var cross = Math.abs(dx*vector[1] - dy*vector[0]);
      if (forward > 0) {
        var score = forward + cross*2.4;
        if (score < bestScore) { bestScore = score; best = i; }
      }
    });
    if (best !== null) { focusIndex = best; focusables[best].focus(); }
  }

  document.addEventListener("keydown", function (event) {
    if (isPlayingScreen) {
      if (event.key === "Escape" || event.key === "Backspace" || event.keyCode === 10009) {
        event.preventDefault(); stopPlayback();
      }
      return;
    }
    if (/^Arrow/.test(event.key)) {
      event.preventDefault(); move(event.key);
    } else if (event.key === "Enter") {
      var active = document.activeElement;
      if (active && active.tagName === "BUTTON") { event.preventDefault(); active.click(); }
    } else if (event.key === "Escape" || event.keyCode === 10009) {
      try { tizen.application.getCurrentApplication().hide(); } catch (e) {}
    }
  });

  document.getElementById("back").addEventListener("click", stopPlayback);
  document.getElementById("browse").addEventListener("click", function () {
    var first = grid.querySelector("button");
    if (first) first.focus();
  });
  window.addEventListener("resize", function () {
    if (isPlayingScreen && window.webapis && webapis.avplay) {
      try { webapis.avplay.setDisplayRect(0,72,window.innerWidth,window.innerHeight-72); } catch (e) {}
    }
  });

  render([]);
  load();
}());
