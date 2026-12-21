# AI review

**Plans → AI Review** sends the ledger to an AI the person connects and gets
back a **Financial Literacy score out of 100**, a score for each of six
areas, what the household does well, and the changes that would raise the
score most. Nothing passes through a server of ours, because there is none:
the app calls the provider directly.

## Connecting an AI

Set up in **Settings → AI review**.

| Provider | What it needs |
| --- | --- |
| Anthropic (Claude) | An API key from console.anthropic.com. Defaults to `claude-opus-5-5`. |
| OpenAI | An API key from platform.openai.com. |
| Google Gemini | An API key from aistudio.google.com. |
| Local model | The address of any server that speaks the OpenAI chat API: Ollama (`http://localhost:11434/v1`), LM Studio (`http://localhost:1234/v1`), llama.cpp, vLLM. A key only if the server asks for one. |

ChatGPT Plus, Claude Pro and Gemini Advanced subscriptions cannot be used by
other apps; the providers only let them in through an API key, billed per use
and separate from a subscription. A review is one request of a few thousand
tokens, so it usually costs cents. A local model costs nothing and the ledger
never leaves the computer, but a small model writes a noticeably weaker review.

**List available models** asks the provider which models the key can use, so
model names never have to be guessed.

**Per machine.** The provider, model, address and base prompt are kept in this
machine's `config.json`; keys go in the OS keychain with every other
credential, one per provider. Neither is written into the ledger.

## What is sent

The app builds a JSON snapshot of the ledger and sends that, never the ledger
file itself:

- **Replaced:** account names (sent as "Checking 1", "Credit 2"), income stream
  names ("Income 1"), earners ("Earner A"), holdings without a ticker
  ("Holding 3").
- **Left out:** institutions, notes of every kind, payees and the names of
  scheduled bills, card charges one by one, family members, and anything
  about stores, devices or the history.
- **Sent as they are:** amounts, account types, debt kinds, rates and payments,
  budget line names and types, bucket and goal names, tickers and asset
  classes, and spending totals by month and by bucket for the last six months.
  These are categories, and the advice is about them.

Before the first review for a provider, the page shows the whole request word
for word and sends nothing until the person agrees. **What is sent** shows it
again at any time. Changing provider or local address asks again.

## How the score is made

AI models score the same ledger differently from run to run, so the app does
the counting and the model does the judging:

1. **The app works out the figures**: savings rate (retirement included),
   emergency-fund months (checking and savings over monthly "Living"
   spending), debt payments to income, high-interest debt (APR of 8% or more),
   credit used, largest holding's share, the retirement balance projected at 6%
   to the target year against 25 times yearly spending, goal funding, and
   actual card spending over the last three months.
2. **A fixed rubric** says how many points each area is worth and what earns
   them: budgeting and cash flow 20, emergency savings 15, debt 20, saving and
   investing 15, retirement 20, goals 10.
3. **The model scores each area** within its points and explains the score.
   The overall score is the **sum of the area scores**, added up by the app,
   never the model's own total.

The **base prompt** sets the reviewer's tone and priorities and can be edited
freely. The rubric and answer format are always added after it, and are
shown read-only under it, so an edited prompt cannot break the scoring or the
answer the app reads back. Where the provider supports it, the model is held
to the answer's JSON schema; local servers that refuse a schema are asked
again without one, and the JSON is found in the reply.

Everything in the answer is treated as untrusted text: trimmed, capped in
length, and checked against the known areas and impact levels before it is
shown or kept.

## Kept in the ledger

Each review is saved in the ledger under `aiReviews`, with the figures it was
scored on, so every computer sees it and the page charts the score over time.
Saving or deleting one is an ordinary edit in History. The ledger keeps the
newest 60. In demo mode a review runs on the made-up figures and is thrown
away with the other demo edits.

A review is the AI's reading of the person's own figures, for learning. It is
not financial, tax or investment advice, and the prompt tells the model not to
recommend securities.
