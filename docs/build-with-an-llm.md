# Build it with an LLM

You do not have to be a programmer. You need patience, one of the coding assistants that can read files and run commands (Claude Code, Codex CLI and similar, on their ordinary paid plan), and the habit of checking each step.

## Get going

1. Clone this repo and open the assistant in its folder. It finds its own instructions in [`AGENTS.md`](../AGENTS.md), with the safety rules; most assistants read that file by themselves.
2. Have it do [try it on one PC](setups/try-on-one-pc.md) with you: player, host and target on one Linux computer (on Windows in WSL), without a DAC and without a sound. Then you know that the build works.
3. Tell it what you have: each computer with CPU, RAM and system, your DAC and how it connects, your network, your music (files, a streaming service, both).
4. Ask it to read [`docs/setups/README.md`](setups/README.md) and [`docs/concepts/premise.md`](concepts/premise.md) and to propose one setup.
5. Make a **new repo of your own** for what you build. This one stays the reference.

First prompt, ready to paste:

> Read README.md, docs/setups/README.md and docs/concepts/premise.md in this repo. My computers: … My DAC: … I want: … Propose the simplest setup that does it and list the steps. Each step must end with something I can check. Ask me what you need to know first. Do not write code yet.

## The order that works

| Step | Why this order |
| --- | --- |
| 1. Sound at all, bit-perfect, with the simplest parts | everything later is compared with this |
| 2. The link: the two [reference programs](../protocol/reference/), then [our receiver](../target/receiver/README.md) with its ALSA output | the first two you can read in one sitting; the third plays |
| 3. The host with no DSP: samples in, same samples out | proves the path before the mathematics starts |
| 4. DSP, one stage at a time, each with a test against exact arithmetic | a wrong filter often still sounds fine |
| 5. The player | convenience comes last, or it hides faults |
| 6. Clean kernels and RAM images | only when the rest works and its counters stay at zero |

## Rules that save you trouble

- **One small step, one check, one commit.** Ask: "what command proves that this works?"
- **Let it read before it writes.** Name the pages. Each chapter ends with prompts that do this.
- **Mind the status line.** `written from documentation, not yet tried` means: expect to debug, and check the linked source when something differs.
- **Make it measure, not guess.** "It should be fine" is not a result. [`measure.md`](measure.md) has the pass marks.
- **Ask for a second opinion.** Start a fresh session, or another model, and say: "Review this for mistakes. You did not write it."
- **Keep notes in the repo**: what runs where, what was decided and why. The assistant forgets between sessions; the file does not.
- **Keep secrets out of the repo**: streaming logins, keys and passwords go in a file git ignores.
- **Ask where things come from.** Have it name the source and licence of every formula or piece of code it takes from others. That keeps your own project free to publish.

## Safety: your ears and your speakers

A software mistake can send full-scale noise to the amplifier.

- Test every new or changed output **with the amplifier off or disconnected**. Look at the DAC's display and at the counters first.
- Then use a cheap speaker or headphones lying on the table, at the lowest level.
- Start levels: the software starts quiet, never at the last loud setting, and refuses jumps upwards.
- A stop or a fault must give silence, never the last buffer again and again.

## Fit the work to a small plan

- One chapter per session. Start a new session when the topic changes; long sessions use up the plan quickly.
- Give the paths of the two or three files that matter, not "read everything".
- For the DSP's hard parts (long filters, modulators) use the strongest model you have; for installation and scripts a smaller one is enough.
