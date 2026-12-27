import { defineConfig } from "vitepress";
import { withMermaid } from "vitepress-plugin-mermaid";

export default withMermaid(
  defineConfig({
    title: "APIResilience-X",
    description:
      "Adaptive Runtime for Detecting, Understanding, and Recovering from Undocumented API Changes",
    base: "/APIResilience-X/",
    appearance: "force-dark",
    cleanUrls: true,
    lastUpdated: true,
    ignoreDeadLinks: false,
    head: [
      ["meta", { name: "theme-color", content: "#F07836" }],
      ["meta", { name: "og:title", content: "APIResilience-X Technical Documentation" }]
    ],
    themeConfig: {
      search: {
        provider: "local"
      },
      outline: {
        level: [2, 3],
        label: "On this page"
      },
      nav: [
        { text: "Guide", link: "/fundamentals/overview" },
        { text: "Architecture", link: "/architecture/workspace" },
        { text: "Subsystems", link: "/subsystems/observation-security" },
        { text: "API & CLI", link: "/reference/rest-api" },
        { text: "Security", link: "/security/threat-model" }
      ],
      sidebar: [
        {
          text: "A. Product & Fundamentals",
          items: [
            { text: "Overview & Problem", link: "/fundamentals/overview" },
            { text: "Operating Model & Goals", link: "/fundamentals/operating-model" }
          ]
        },
        {
          text: "B. System Architecture",
          items: [
            { text: "Six-Crate Rust Workspace", link: "/architecture/workspace" },
            { text: "Control Plane, UI & TUI", link: "/architecture/control-plane" }
          ]
        },
        {
          text: "C–G. Core Subsystems",
          items: [
            { text: "C. Observation & SSRF Guard", link: "/subsystems/observation-security" },
            { text: "D. Behavioural Fingerprinting", link: "/subsystems/fingerprinting" },
            { text: "E. Drift Intelligence", link: "/subsystems/drift-intelligence" },
            { text: "F. Dependency Intelligence", link: "/subsystems/dependency-intelligence" },
            { text: "G. Adapter Synthesis & Recovery", link: "/subsystems/adapter-synthesis" },
            { text: "G2. Worked Rename Example", link: "/subsystems/rename-walkthrough" }
          ]
        },
        {
          text: "H. Database & Audit",
          items: [
            { text: "SQLite Schema & Migrations V1–V8", link: "/storage/sqlite-migrations" },
            { text: "Audit Hash Chain & Outbox", link: "/storage/audit-outbox" }
          ]
        },
        {
          text: "I–K. Reference & Operations",
          items: [
            { text: "I. REST API Reference", link: "/reference/rest-api" },
            { text: "J. CLI & Ratatui TUI Handbook", link: "/reference/cli-tui" },
            { text: "K. Operator Handbook", link: "/operations/operator-handbook" },
            { text: "K2. Simulator & 8 Scenarios", link: "/operations/simulators" }
          ]
        },
        {
          text: "L–N. Security, Dev & Testing",
          items: [
            { text: "L. Security & Threat Model", link: "/security/threat-model" },
            { text: "M. Developer & Contributor Guide", link: "/development/contributor-guide" },
            { text: "N. Testing & Known Limitations", link: "/development/testing-limitations" },
            { text: "GitHub Pages Setup", link: "/operations/github-pages" }
          ]
        }
      ],
      socialLinks: [
        { icon: "github", link: "https://github.com/tejas-ingle/APIResilience-X" }
      ],
      footer: {
        message: "APIResilience-X — Native Rust Runtime · v0.1.0",
        copyright: "MIT License"
      }
    }
  })
);
