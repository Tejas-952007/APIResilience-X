<script setup lang="ts">
import { useRoute } from "vitepress";
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";

type ReadMode = "quick" | "guided" | "deep";

const route = useRoute();
const mode = ref<ReadMode>("guided");
const focusMode = ref(false);
const progressPct = ref(0);
const readMinutes = ref(2);
const currentSection = ref("Introduction");
const savedScrollY = ref<number | null>(null);

const MODE_KEY = "arx.reader.mode";
const FOCUS_KEY = "arx.reader.focus";

function scrollKey(path: string): string {
  return `arx.reader.scroll:${path}`;
}

function applyClasses() {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  root.dataset.arxMode = mode.value;
  root.classList.toggle("arx-focus-mode", focusMode.value);

  const deepDetails = document.querySelectorAll<HTMLDetailsElement>("details.arx-deep-dive");
  deepDetails.forEach((d) => {
    d.open = mode.value === "deep";
  });
}

function setMode(next: ReadMode) {
  mode.value = next;
  if (typeof localStorage !== "undefined") {
    localStorage.setItem(MODE_KEY, next);
  }
  applyClasses();
}

function toggleFocus() {
  focusMode.value = !focusMode.value;
  if (typeof localStorage !== "undefined") {
    localStorage.setItem(FOCUS_KEY, focusMode.value ? "1" : "0");
  }
  applyClasses();
}

function measureDoc() {
  if (typeof document === "undefined") return;
  const docEl = document.querySelector(".vp-doc");
  if (!docEl) return;
  const text = docEl.textContent || "";
  const words = text.trim().split(/\s+/).filter(Boolean).length;
  readMinutes.value = Math.max(1, Math.round(words / 200));

  const headings = Array.from(docEl.querySelectorAll<HTMLElement>("h1, h2, h3"));
  let active = headings[0]?.textContent?.replace(/#$/, "").trim() || "Overview";
  for (const h of headings) {
    if (h.getBoundingClientRect().top <= 140) {
      active = h.textContent?.replace(/#$/, "").trim() || active;
    }
  }
  currentSection.value = active;
}

function onScroll() {
  if (typeof window === "undefined" || typeof document === "undefined") return;
  const scrollTop = window.scrollY;
  const docHeight = document.documentElement.scrollHeight - window.innerHeight;
  progressPct.value =
    docHeight > 0 ? Math.min(100, Math.max(0, Math.round((scrollTop / docHeight) * 100))) : 0;

  if (scrollTop > 120 && typeof localStorage !== "undefined") {
    localStorage.setItem(scrollKey(route.path), String(Math.round(scrollTop)));
  }
  measureDoc();
}

function resumeScroll() {
  if (typeof window === "undefined" || savedScrollY.value === null) return;
  window.scrollTo({ top: savedScrollY.value, behavior: "smooth" });
  savedScrollY.value = null;
}

function onKeyDown(e: KeyboardEvent) {
  if (!e.altKey) return;
  if (e.key === "1") {
    e.preventDefault();
    setMode("quick");
  } else if (e.key === "2") {
    e.preventDefault();
    setMode("guided");
  } else if (e.key === "3") {
    e.preventDefault();
    setMode("deep");
  } else if (e.key.toLowerCase() === "f") {
    e.preventDefault();
    toggleFocus();
  }
}

function checkSavedScroll() {
  if (typeof localStorage === "undefined") return;
  const raw = localStorage.getItem(scrollKey(route.path));
  const y = raw ? Number(raw) : 0;
  savedScrollY.value = Number.isFinite(y) && y > 260 ? y : null;
}

onMounted(() => {
  if (typeof localStorage !== "undefined") {
    const saved = localStorage.getItem(MODE_KEY);
    if (saved === "quick" || saved === "guided" || saved === "deep") {
      mode.value = saved;
    }
    focusMode.value = localStorage.getItem(FOCUS_KEY) === "1";
  }
  applyClasses();
  measureDoc();
  checkSavedScroll();
  window.addEventListener("scroll", onScroll, { passive: true });
  window.addEventListener("keydown", onKeyDown);
});

onBeforeUnmount(() => {
  if (typeof window === "undefined") return;
  window.removeEventListener("scroll", onScroll);
  window.removeEventListener("keydown", onKeyDown);
});

watch(
  () => route.path,
  async () => {
    await nextTick();
    applyClasses();
    measureDoc();
    checkSavedScroll();
    progressPct.value = 0;
  }
);
</script>

<template>
  <div class="arx-progress-track" aria-hidden="true">
    <div class="arx-progress-fill" :style="{ width: progressPct + '%' }" />
  </div>

  <div class="arx-reader-bar" role="region" aria-label="Smart reader controls">
    <div class="arx-reader-meta">
      <span class="arx-pill">{{ readMinutes }} min read</span>
      <span class="arx-pill">{{ progressPct }}% read</span>
      <span class="arx-section-name" :title="currentSection">{{ currentSection }}</span>
    </div>

    <div class="arx-reader-modes" role="toolbar" aria-label="Reading mode">
      <button
        type="button"
        class="arx-mode-btn"
        :class="{ active: mode === 'quick' }"
        :aria-pressed="mode === 'quick'"
        title="Concise overview and key takeaways (Alt+1)"
        @click="setMode('quick')"
      >
        Quick Read
      </button>
      <button
        type="button"
        class="arx-mode-btn"
        :class="{ active: mode === 'guided' }"
        :aria-pressed="mode === 'guided'"
        title="Conversational step-by-step guide (Alt+2)"
        @click="setMode('guided')"
      >
        Guided Read
      </button>
      <button
        type="button"
        class="arx-mode-btn"
        :class="{ active: mode === 'deep' }"
        :aria-pressed="mode === 'deep'"
        title="Expand all technical walkthroughs and edge cases (Alt+3)"
        @click="setMode('deep')"
      >
        Deep Dive
      </button>
      <button
        type="button"
        class="arx-mode-btn"
        :class="{ active: focusMode }"
        :aria-pressed="focusMode"
        title="Hide sidebars for distraction-free reading (Alt+F)"
        @click="toggleFocus"
      >
        {{ focusMode ? "Exit Focus" : "Focus Mode" }}
      </button>
    </div>
  </div>

  <div v-if="savedScrollY !== null" class="arx-resume-banner">
    <span>You previously read part of this chapter.</span>
    <div class="arx-resume-actions">
      <button type="button" class="arx-mode-btn active" @click="resumeScroll">
        Resume position
      </button>
      <button type="button" class="arx-mode-btn" @click="savedScrollY = null">Dismiss</button>
    </div>
  </div>
</template>
