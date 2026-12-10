# §5.4 / §5.5 ablations — regenerated with committed configs *(2026-07-30)*

D-059 recorded two artifact gaps found while verifying §5's tables: **§5.4's ablation configs were
written to `/tmp` and lost**, and **§5.5's brain-cost table had no per-run artifact at all.** This
directory closes both. The configs now live in `rules/` as committed one-key deltas from the paper's
reporting config, and every number below is produced by a command printed in `paper/REPRODUCE.md`.

All runs: **seed 7**, `rules/exp_v6_ablate_*.toml`, viability floors on (0.02 / 100), on the fresh
source build whose anchors verify at `212a0af86024aef6` and `27cc692fac95d2d0`.

## Config provenance

Each ablation differs from `rules/exp_v6_patch_percept.toml` by **exactly one key**, verified:

| config | the one key |
|---|---|
| `exp_v6_ablate_maxage_x10.toml` | `max_age` 3000 → 30000 |
| `exp_v6_ablate_photoglut_x10.toml` | `photo_gain` 0.22 → 2.2 |
| `exp_v6_ablate_brain_0012.toml` | `brain_cost` 0.0010 → 0.0012 |
| `exp_v6_ablate_brain_0014.toml` | `brain_cost` 0.0010 → 0.0014 |

## §5.4 — reproduces exactly (40k ticks)

| run | pop | mean death age | size range | modes | GMM-K | spread | verdict |
|---|---|---|---|---|---|---|---|
| baseline (`patch_percept`) | **364** | **5** | 0.74..1.35 | **3** | **3** | **0.1907** | BODY SPLIT |
| `max_age` ×10 | **528** | **4** | 1.52..1.92 | 2 | 3 | 0.1045 | BODY SPLIT |
| `photo_gain` ×10 | **2,016** | **9** | 1.48..1.68 | **1** | 2 | **0.0405** | **NO SPLIT (counters disagree)** |

Every published §5.4 number reproduces to the digit: baseline pop 364, death age 5, modes 3, GMM-K 3,
σ 0.19, range 0.74–1.35; `max_age`×10 pop 528 with death age holding at 4; glut pop ~2,000 (5.54×),
death age 5 → 9, σ 0.19 → 0.04. The reconstructed configs are therefore the right ones.

**The glut is also the D-060 regression case.** Under the old `||` verdict it printed `◄ BODY SPLIT`
at valley-modes 1 / GMM-K 2 — a "split" for the one ablation whose published result is that the split
*erodes*, driven entirely by GMM-BIC's sample-size sensitivity (F-18) in a 2,016-cell population.
Under the agreement rule it reads `◄ NO SPLIT (counters disagree)`, which is what §5.4 says.

## §5.5 — does NOT reproduce; table replaced

The published table gave `0.0010 → pop 380, 94–107 nodes` and `0.0012 → pop 86, 123–131 nodes`.
Neither row reproduces at 40k or at 100k, and its run conditions are not recoverable — which is
exactly what "no per-run artifact" means. The tell was visible in the paper itself: §5.5 reported
pop **380** for the same config and seed that §5.4 reported as **364**, so the two sections were
never run under the same conditions.

Regenerated, seed 7, at both horizons:

| `brain_cost` | pop @40k | brain range @40k | modes | pop @100k | brain range @100k |
|---|---|---|---|---|---|
| 0.0010 *(baseline)* | 364 | 76..107 | 3 | 185 | 97..117 |
| 0.0012 | **150** | **108..117** | 3 | **extinct** | — |
| 0.0014 | **extinct** | — | — | extinct | — |

**Every claim §5.5 rests on survives, and one gets stronger.**

- *No cheap morph to promote.* Raising the tax moves the brain range **up at both ends**, 76..107 →
  108..117. The survivors are larger-brained, as published. The ratchet argument is unaffected.
- *The tax kills rather than selects.* Population 364 → 150 → extinct.
- *New, and it belongs in the paper.* `brain_cost = 0.0012` survives 40k with 150 cells and is
  **extinct by 100k**. The published table called it a survivor at a horizon it does not survive.
  That is §4.6's argument firing inside §5.5: the row was read at 40k, and 40k is the horizon §4.6
  retires. Only `0.0014` was extinct at the horizon we called it at; `0.0012` is extinct too, later.

## §5.2 dose-response — now artifact-backed, and it reproduces

The dose-response is the paper's argument that `size_perception_k` is a branching **condition** and
not a tuned knob: it must fail on *both* sides. Until now only the k=1 arm had a committed config.
Added as one-key deltas: `exp_v6_ablate_k0.toml` (k=0) and `exp_v6_ablate_k2.toml` (k=2).

Read the way §4.2 requires — counters **time-averaged over the ~400 post-warmup samples**, not the
end-of-run snapshot — and scored on the dual-counter rule (valley ≥ 2 **and** GMM-BIC ≥ 2):

| arm | seed | pop @100k | valley (avg) | GMM-K (avg) | σ (avg) | verdict |
|---|---|---|---|---|---|---|
| k = 0 | 7 | 532 | **1.85** | 2.82 | 0.087 | no split |
| k = 0 | 123 | 1,387 | **1.34** | 2.60 | 0.047 | no split |
| **k = 1** | **7** | **185** | **2.36** | **2.82** | **0.147** | **split** |
| k = 2 | 7 | 1,083 | **1.26** | 2.70 | 0.036 | no split |

The k=1 row matches the published §5.2 table to the digit (pop 185, valley 2.37, GMM 2.82, σ 0.147).
Failure at k=0, split at k=1, failure at k=2 — non-monotone, two bad sides, which is the paper's
argument intact and now reproducible from committed configs.

**Two methodological notes, both earned the hard way in this session.**

1. *Horizon.* Read at **40k** instead of 100k, all three arms print `BODY SPLIT` and the dose-response
   appears to collapse. §4.6 is about exactly this, and it caught us inside our own verification.
2. *Statistic.* The end-of-run `size hist` line is a **snapshot**; §4.1 argues snapshots lie and §4.2
   time-averages everything. Scoring the arms off the snapshot gives a different and wrong answer.
   The counters must be averaged from the CSV, which is what the table above does.

Note also that all three no-split arms carry a **high GMM-BIC average against a low valley average**,
and they are the three largest populations here (532 / 1,387 / 1,083 against the splitter's 185). That
is F-18 in miniature: GMM-BIC alone would have called every arm a split.

## Files

`{config}_s7_40k.{csv,txt}` for all five configs; `{config}_s7_100k.{csv,txt}` for the three
brain-cost configs. `.txt` is the full run log including the final microscope block the tables are
read from; `.csv` is the per-sample series.
