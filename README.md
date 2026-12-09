# Deedline

WhatsApp lead-qualification agent — working prototype. Every inbound lead gets an instant reply in their language (EN/RU/AR), is qualified against the broker's thresholds, and is handed over with a booked viewing slot.

_(Original description: whatsapp lead qualification)_

A working prototype of the Dubai broker lead agent: every inbound WhatsApp lead
gets an instant reply in their own language (EN/RU/AR), is qualified through a
7-field scorecard, and is handed to the broker with a lead card and booked
viewing slot — 24/7.

## Run it

```bash
cargo run --bin demo      # 5 scripted lead conversations, no server needed
cargo run --bin server    # webhook server on 127.0.0.1:8080
cargo test                # unit + live HTTP integration tests
```

The demo prints full transcripts for: a Russian buyer (hot lead → booking), an
English renter (financing step skipped), a "just looking" lead (nurture path),
an instant human-escalation, and a post-handoff follow-up relay.

## Architecture

```
Lead's WhatsApp
      │
      ▼
Meta WhatsApp Cloud API (webhook, Meta payload shape)
      │
      ▼
axum server (src/web.rs)  ──►  engine (src/engine.rs)
      │                          conversation state machine
      │                          extraction + scoring
      │                          broker notifications
      ▼
JSON store (data/leads.json), one row per lead
```

- `src/engine.rs` — the product: stage machine `New → Intent → Budget → Area →
  Timeline → (Financing) → Name → Booking → HandedOff`, plus `Nurture` and
  `Escalated` paths, hot/warm/nurture scoring against per-broker thresholds,
  miss-handling (reprompt once, escalate after 2 misses), and any-stage
  human-escalation keywords.
- `src/lang.rs` — all reply templates in EN/RU/AR with language auto-detection
  (script-based). Slot names localize per language.
- `src/web.rs` — Meta WhatsApp webhook: GET verification handshake
  (`hub.verify_token`), POST payload parsing (`entry[].changes[].value.messages`),
  multi-tenant routing by the broker's `display_phone_number`.
- `brokers.json` — tenant config: names, numbers, qualification thresholds
  (`min_budget_aed`, `min_rent_monthly_aed`, `max_timeline_months`).
- `src/bin/demo.rs` — scripted end-to-end conversations.
- `tests/web_smoke.rs` — integration test speaking raw HTTP over TCP to the
  real axum server, plus engine lifecycle and escalation tests.

## What is real vs. mocked

| Component | Status |
|---|---|
| Conversation engine, state machine, scoring, handoff | **Real** |
| Webhook payload shape + verification handshake | **Real** (matches Meta's format) |
| Multi-tenant config + lead persistence | **Real** (JSON file) |
| WhatsApp send | **Real when env is set** — set `WHATSAPP_TOKEN` + `WHATSAPP_PHONE_NUMBER_ID` and every outbound message goes through the Cloud API (`src/whatsapp.rs`); without them the server runs in mock mode and prints to stdout |
| NLP extraction | **LLM when env is set** — set `LLM_API_KEY` (optionally `LLM_API_BASE`, `LLM_MODEL`) and every message gets one structured-extraction call (`src/llm.rs`); without it, deterministic parsers handle common phrasings in EN/RU/AR. Multi-field messages skip ahead ("buy, 1.2m, JVC" jumps straight to the right question) |
| Follow-up scheduler | **Stubbed** — nurture leads are flagged and sent to the broker; wire a tokio interval task to emit day-3/day-14 messages |
| Calendar | **Stubbed** — fixed slots; replace `parse_slot`/`offer_slots` with a calendar link |

## Environment variables

| Variable | Purpose |
|---|---|
| `WHATSAPP_TOKEN` | Cloud API access token (temporary 24h for dev, system-user token for prod — never commit it) |
| `WHATSAPP_PHONE_NUMBER_ID` | From WhatsApp → API Setup in the Meta app dashboard |
| `WHATSAPP_VERIFY_TOKEN` | Webhook verification string Meta must echo (defaults to `vibe-demo-token`) |
| `LLM_API_KEY` | Optional. Enables LLM field extraction (any OpenAI-compatible /chat/completions endpoint) |
| `LLM_API_BASE` | Defaults to `https://api.mistral.ai/v1` |
| `LLM_MODEL` | Defaults to `mistral-small-latest` |

```bash
export WHATSAPP_TOKEN=EAAG...
export WHATSAPP_PHONE_NUMBER_ID=123456789012345
cargo run --bin server
```

The WhatsApp test number can message only up to 5 pre-approved recipient
numbers (add them in API Setup under "To"). Broker config lives in
`brokers.json`; `display_phone` is the number leads message, `broker_phone`
is where handoff notifications go.

## Wire-up checklist (production path)

1. Meta developer app → WhatsApp product → business verification (1–2 weeks,
   start immediately).
2. ~~Add an HTTP client and implement the send-message call~~ — done:
   `src/whatsapp.rs`, enabled via `WHATSAPP_TOKEN` + `WHATSAPP_PHONE_NUMBER_ID`.
3. Point the Meta webhook to `https://<host>/webhook` with
   `hub.verify_token` matching `WHATSAPP_VERIFY_TOKEN`.
4. Replace the heuristic `parse_*` functions with a single LLM extraction call
   (send conversation + current stage, get back structured fields). The state
   machine stays — only extraction changes.
5. Add PDPL-compliant data retention and a listing sheet per broker (CSV →
   system prompt / vector store for factual listing answers only).
6. Harden: rate limiting, media messages, template messages for outbound
   initiation, per-broker API keys.

## Kill-metrics (track these in the pilot)

Per broker, before vs. after: % leads answered <5 min, % answered at all,
qualified conversations, viewings booked. If viewing-booked rate doesn't move
in the 2-week pilot, the thesis is dead — that signal is why the prototype logs
every stage transition.
