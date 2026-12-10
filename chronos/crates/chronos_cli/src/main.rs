//! Headless runner for the soup. Deterministic — no rendering.
//!   cargo run -p chronos --release -- --seed 123 --ticks 20000
//!   cargo run -p chronos --release -- --seed 123 --ticks 20000 --check
//!   cargo run -p chronos --release -- --seed 123 --ticks 20000 --save-bank bank.txt
//!   cargo run -p chronos --release -- --seed 7 --seed-bank bank.txt   (re-seed from saved genomes)

use chronos_core::{parse_genomes, Config, Genome, World};

struct Args {
    seed: u64,
    ticks: u64,
    every: u64,
    check: bool,
    rules: String,
    save_bank: Option<String>,
    seed_bank: Option<String>,
    csv: Option<String>,
    invasion: Option<String>, // PHASE 0.2 — "size" or "brain": the rare-morph invasion/rebound assay
    rebound: u64,             // ticks to watch the rebound after culling
    svg_bodies: Option<String>, // v6 Stage C — render a gallery of evolved bodies (sensor cones) to SVG
    invasion_csv: Option<String>, // per-tick rebound trajectory for the invasion assay (Fig 2 = a real path, not an interpolation)
}

fn parse_args() -> Args {
    let mut a = Args {
        seed: 123,
        ticks: 20_000,
        every: 2000,
        check: false,
        rules: "rules/world.toml".to_string(),
        save_bank: None,
        seed_bank: None,
        csv: None,
        invasion: None,
        rebound: 15_000,
        svg_bodies: None,
        invasion_csv: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--seed" => a.seed = it.next().and_then(|s| s.parse().ok()).unwrap_or(a.seed),
            "--ticks" => a.ticks = it.next().and_then(|s| s.parse().ok()).unwrap_or(a.ticks),
            "--every" => a.every = it.next().and_then(|s| s.parse().ok()).unwrap_or(a.every),
            "--rules" => a.rules = it.next().unwrap_or(a.rules),
            "--save-bank" => a.save_bank = it.next(),
            "--seed-bank" => a.seed_bank = it.next(),
            "--csv" => a.csv = it.next(),
            "--invasion" => a.invasion = it.next(),
            "--rebound" => a.rebound = it.next().and_then(|s| s.parse().ok()).unwrap_or(a.rebound),
            "--svg-bodies" => a.svg_bodies = it.next(),
            "--invasion-csv" => a.invasion_csv = it.next(),
            "--check" => a.check = true,
            "-h" | "--help" => {
                println!("usage: chronos --seed N --ticks M [--rules p] [--every K] [--check] [--save-bank p] [--seed-bank p] [--csv p]");
                std::process::exit(0);
            }
            other => eprintln!("(ignoring unknown arg: {})", other),
        }
    }
    a
}

/// P0-B — write the trait-over-time history to CSV for offline plotting.
fn write_csv(path: &str, w: &World) -> std::io::Result<()> {
    let mut s = String::from(
        "tick,pop,producers,predators,scavengers,mean_size,mean_attack,mean_membrane,mean_brain,mean_learning,species,predations,integration,mimicry,bonded_frac,mean_cluster,max_cluster,struct_integ,mean_speed,mean_disp,lineage_eff,lineage_dom,ecotype_eff,ecotype_dom,lifespan_ratio,attack_std,membrane_std,size_std,brain_std,mean_protein,brain_modes,patch0_pop,patch1_pop,patch2_pop,patch0_modes,patch1_modes,patch2_modes,size_modes,gmm_size_k,gmm_brain_k,size_lo,size_hi,brain_lo,brain_hi,mean_realized_size,realized_spread,grow_wired_frac\n",
    );
    for r in &w.history {
        s.push_str(&format!(
            "{},{},{},{},{},{:.4},{:.4},{:.4},{:.4},{:.4},{},{},{:.4},{:.4},{:.4},{:.4},{},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.5},{:.4},{:.4},{:.4},{:.4},{:.4},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.4},{:.4},{:.4}\n",
            r.tick, r.pop, r.producers, r.predators, r.scavengers,
            r.mean_size, r.mean_attack, r.mean_membrane, r.mean_brain, r.mean_learning, r.species, r.predations, r.integration, r.mimicry,
            r.bonded_frac, r.mean_cluster, r.max_cluster, r.struct_integ, r.mean_speed, r.mean_disp,
            r.lineage_eff, r.lineage_dom, r.ecotype_eff, r.ecotype_dom, r.lifespan_ratio,
            r.attack_std, r.membrane_std, r.size_std, r.brain_std, r.mean_protein,
            r.brain_modes, r.patch_pop[0], r.patch_pop[1], r.patch_pop[2], r.patch_modes[0], r.patch_modes[1], r.patch_modes[2],
            r.size_modes, r.gmm_size_k, r.gmm_brain_k, r.size_lo, r.size_hi, r.brain_lo, r.brain_hi,
            r.mean_realized_size, r.realized_spread, r.grow_wired_frac
        ));
    }
    std::fs::write(path, s)
}

fn load_bank(path: &str) -> Vec<Genome> {
    match std::fs::read_to_string(path) {
        Ok(s) => {
            let g = parse_genomes(&s);
            eprintln!("seed-bank: loaded {} genomes from {}", g.len(), path);
            g
        }
        Err(e) => {
            eprintln!("seed-bank: could not read {} ({})", path, e);
            Vec::new()
        }
    }
}

fn run(seed: u64, ticks: u64, every: u64, verbose: bool, cfg: Config, bank: &[Genome]) -> World {
    let mut w = World::with_config_bank(seed, cfg, bank);
    if verbose {
        println!(
            "seed {} | {}x{} toroidal | {} cells | {} World-DNA regions{}",
            seed, w.cfg.width, w.cfg.height, w.alive_count(), w.regions.len(),
            if bank.is_empty() { String::new() } else { format!(" | seeded from {} bank genomes", bank.len()) }
        );
    }
    for _ in 0..ticks {
        w.step();
        if verbose && w.tick % every == 0 {
            println!(
                "  tick {:>7} | pop {:>5} | species {:>3} | max-brain {:>3} | predations {:>7}",
                w.tick, w.alive_count(), w.stats.species, w.stats.max_brain, w.stats.predations
            );
        }
    }
    w
}

fn main() {
    let a = parse_args();
    let cfg = Config::load_or_default(&a.rules);
    let bank = a.seed_bank.as_deref().map(load_bank).unwrap_or_default();

    if a.check {
        let h1 = run(a.seed, a.ticks, a.every, false, cfg, &bank).hash();
        let h2 = run(a.seed, a.ticks, a.every, false, cfg, &bank).hash();
        println!("determinism check:\n  run 1 hash: {:016x}\n  run 2 hash: {:016x}", h1, h2);
        println!("  {}", if h1 == h2 { "PASS — same seed + same rules = same world" } else { "FAIL — nondeterminism!" });
        if h1 != h2 { std::process::exit(1); }
        return;
    }

    // PHASE 0.2 — rare-morph INVASION / REBOUND assay (the causal test of negative frequency-
    // dependence). Warm up to the radiated state, CULL one morph down to rarity, then watch: a
    // negatively-frequency-dependent (real-niche) morph REBOUNDS when rare; frozen drift stays rare.
    // Pure experiment (only runs with --invasion); deterministic; never touches normal runs.
    if let Some(axis) = a.invasion {
        // axis ∈ {size, brain, midsize, midbrain}. "mid*" culls the MIDDLE band → the
        // intermediate-fitness-VALLEY test (Phase 1): if the middle does NOT rebound, it is selected
        // against = a real disruptive valley (two niches); if it rebounds, the middle is viable (a
        // continuum/ratchet, not a clean two-niche split). Plain axes cull the LOW morph → the
        // negative-frequency-dependence test.
        let is_mid = axis.starts_with("mid");
        let base = axis.trim_start_matches("mid");
        let val = move |c: &chronos_core::Cell| -> f32 {
            if base == "brain" { c.genome.brain.complexity() as f32 } else { c.genome.size }
        };
        let mut w = run(a.seed, a.ticks, a.every, false, cfg, &bank);
        let mut vals: Vec<f32> = w.cells.iter().filter(|c| c.alive).map(&val).collect();
        vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        if vals.len() < 30 { eprintln!("invasion: population too small ({})", vals.len()); return; }
        let (p33, med, p67) = (vals[vals.len() / 3], vals[vals.len() / 2], vals[2 * vals.len() / 3]);
        // TARGET = the morph we make rare. mid: the middle third; plain: the low half.
        let in_target = move |c: &chronos_core::Cell| -> bool {
            let v = val(c);
            if is_mid { v >= p33 && v < p67 } else { v < med }
        };
        let n_target = |w: &chronos_core::World| w.cells.iter().filter(|c| c.alive && in_target(c)).count();
        let n_rest = |w: &chronos_core::World| w.cells.iter().filter(|c| c.alive && !in_target(c)).count();
        let (t0_full, r0) = (n_target(&w), n_rest(&w));
        let mut seen = 0u64; // CULL target to ~5% (keep every 20th, deterministic)
        for c in w.cells.iter_mut() {
            if c.alive && in_target(c) { if seen % 20 != 0 { c.alive = false; } seen += 1; }
        }
        let t0 = n_target(&w);
        let label = if is_mid { "MIDDLE band" } else { "low morph" };
        println!("=== invasion assay: axis={} (cull {}) ===", axis, label);
        println!("warmup {} ticks · band [{:.3},{:.3}] med {:.3} · pre-cull target/rest {}/{} · culled target to {} ({:.1}%)",
            a.ticks, if is_mid {p33} else {f32::MIN}, if is_mid {p67} else {med}, med, t0_full, r0, t0,
            100.0 * t0 as f32 / (t0 + r0).max(1) as f32);
        let start_frac = t0 as f32 / (t0 + n_rest(&w)).max(1) as f32;
        // Fig 2 fix — log the FULL rebound trajectory per tick (not just 5 checkpoints) so the keystone
        // figure is a real logged path, not a monotone interpolation between measured endpoints.
        let mut traj: Vec<(u64, usize, usize)> = Vec::new(); // (tick_since_cull, target, rest)
        if a.invasion_csv.is_some() { traj.push((0, t0, n_rest(&w))); }
        for t in 0..a.rebound {
            w.step();
            if a.invasion_csv.is_some() { traj.push((t + 1, n_target(&w), n_rest(&w))); }
            if (t + 1) % (a.rebound / 5).max(1) == 0 {
                let (tt, rr) = (n_target(&w), n_rest(&w));
                println!("  +{:>6} ticks · target {:>5} · rest {:>5} · target frac {:.3}", t + 1, tt, rr, tt as f32 / (tt + rr).max(1) as f32);
            }
        }
        if let Some(path) = &a.invasion_csv {
            let mut s = String::from("tick_since_cull,target,rest,target_frac\n");
            for (tk, tg, rs) in &traj {
                s.push_str(&format!("{},{},{},{:.5}\n", tk, tg, rs, *tg as f32 / (*tg + *rs).max(1) as f32));
            }
            match std::fs::write(path, &s) {
                Ok(_) => println!("wrote {} per-tick invasion samples -> {}", traj.len(), path),
                Err(e) => eprintln!("could not write invasion csv {}: {}", path, e),
            }
        }
        let (tf, rf) = (n_target(&w), n_rest(&w));
        let end_frac = tf as f32 / (tf + rf).max(1) as f32;
        let tgt_growth = if t0 > 0 { (tf as f32 / t0 as f32).ln() / a.rebound as f32 } else { f32::NEG_INFINITY };
        let rest_growth = if r0 > 0 { (rf as f32 / r0 as f32).ln() / a.rebound as f32 } else { 0.0 };
        println!("target per-capita growth {:.2e}/tick · rest {:.2e}/tick · target frac {:.3} -> {:.3}", tgt_growth, rest_growth, start_frac, end_frac);
        let rebounded = end_frac > start_frac * 1.5;
        let bounded = (0.15..=0.85).contains(&end_frac);
        let verdict = if is_mid {
            // VALLEY test: the middle should FAIL to rebound (selected against).
            if tf == 0 { "MIDDLE went EXTINCT when rare -> a strong disruptive VALLEY (mid selected against = two real niches)" }
            else if !rebounded { "MIDDLE stayed rare / didn't recover -> a disruptive VALLEY (mid is the unfit antimode)" }
            else { "MIDDLE rebounded -> NO valley: the middle is viable (continuum/ratchet, not a clean two-niche split)" }
        } else {
            // negative-frequency-dependence test.
            if tf == 0 { "rare went EXTINCT -> NOT a maintained niche" }
            else if rf == 0 { "rest FIXATED (rare engulfed the pop) -> NOT a stable split (drift across a static threshold) [neg-control signature]" }
            else if rebounded && bounded { "REBOUNDS to stable COEXISTENCE -> NEGATIVE frequency-dependence = a REAL maintained niche" }
            else if rebounded { "rebounded but overshot toward fixation -> AMBIGUOUS (possible static-threshold drift)" }
            else { "stayed rare / kept shrinking -> NOT frequency-dependent" }
        };
        println!("VERDICT: {}", verdict);
        return;
    }

    let w = run(a.seed, a.ticks, a.every, true, cfg, &bank);

    // trophic split BY FEEDING BEHAVIOR (v3) — the real emergent food web, not a gene proxy
    let (mut prod, mut pred, mut scav, mut idle) = (0u32, 0u32, 0u32, 0u32);
    let (mut sum_size, mut sum_atk, mut sum_memb, mut sum_learn) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let alive = w.alive_count().max(1) as f64;
    for c in w.cells.iter().filter(|c| c.alive) {
        match c.last_feed {
            chronos_core::FEED_PREDATION => pred += 1,
            chronos_core::FEED_SCAVENGE => scav += 1,
            chronos_core::FEED_PHOTO => prod += 1,
            _ => idle += 1,
        }
        sum_size += c.genome.size as f64;
        sum_atk += c.genome.attack as f64;
        sum_memb += c.genome.membrane as f64;
        sum_learn += c.genome.learning_rate as f64;
    }
    println!("\n=== final ===");
    println!("population      {}", w.alive_count());
    println!("species         {}", w.stats.species);
    println!("max brain size  {}", w.stats.max_brain);
    println!("predations      {}", w.stats.predations);
    println!("trophic (fed this tick)  producers {} | predators {} | scavengers {} | idle {}", prod, pred, scav, idle);
    println!("mean size       {:.3}  (genotype birth baseline — the master axis)", sum_size / alive);
    if let Some(s) = w.history.last() {
        // v6 lever #2 — realized-size phenotype (only meaningful when mass_plasticity is on)
        println!("mean realized   {:.3}  (somatic body within life; spread |realized−birth| {:.3})", s.mean_realized_size, s.realized_spread);
        println!("grow-wired frac {:.3}  (cells with an active OUT_GROW node → decline-ability readout)", s.grow_wired_frac);
    }
    println!("mean attack     {:.3}  (evolved predatory weaponry)", sum_atk / alive);
    println!("mean membrane   {:.3}  (evolved defense)", sum_memb / alive);
    println!("mean learning   {:.3}  (within-life plasticity gene; >baseline ⇒ learning pays)", sum_learn / alive);
    let (integ_mean, integ_peak) = w.integration_summary();
    println!("integration Λ   {:.3} mean · {:.3} peak  (Φ-proxy: 0=independent, 1=coordinated unit)", integ_mean, integ_peak);
    println!("mimicry index   {:.3}  (cross-lineage colour-kin: 0=tags honest, →1=mimicry/convergence)", w.mimicry_index());
    let (bonded_frac, mean_cluster, max_cluster) = w.cluster_summary();
    let mean_adh = w.cells.iter().filter(|c| c.alive).map(|c| c.genome.adhesion as f64).sum::<f64>() / alive;
    let (sigma_mean, sigma_peak) = w.structural_integration_summary();
    println!("multicellularity {:.1}% bonded · mean cluster {:.1} · largest {} · mean adhesion gene {:.3}  (affordance D)",
        bonded_frac * 100.0, mean_cluster, max_cluster, mean_adh);
    println!("structural Σ    {:.3} mean · {:.3} peak  · propagules shed {}  (D3: the sessile-organism detector)",
        sigma_mean, sigma_peak, w.stats.propagules);
    let mean_speed = w.cells.iter().filter(|c| c.alive).map(|c| c.speed as f64).sum::<f64>() / alive;
    let mean_disp = w.history.last().map(|s| s.mean_disp).unwrap_or(0.0);
    let (wf, hf) = (w.cfg.width as f32, w.cfg.height as f32);
    let (max_disp, mean_age, max_age_seen) = {
        let (mut mx, mut agesum, mut amax, mut nn) = (0.0f32, 0.0f64, 0u32, 0u32);
        for c in w.cells.iter().filter(|c| c.alive) {
            let mut ddx = (c.x - c.birth_x).abs(); if ddx > wf*0.5 { ddx = wf - ddx; }
            let mut ddy = (c.y - c.birth_y).abs(); if ddy > hf*0.5 { ddy = hf - ddy; }
            mx = mx.max((ddx*ddx+ddy*ddy).sqrt()); agesum += c.age as f64; amax = amax.max(c.age); nn += 1;
        }
        (mx, if nn>0 { agesum/nn as f64 } else { 0.0 }, amax)
    };
    println!("motility        {:.4} mean |v|  ·  migration mean {:.2} / MAX {:.1} dist-from-birth  ·  age mean {:.0} / max {}  (v5: turnover-bias check)",
        mean_speed, mean_disp, max_disp, mean_age, max_age_seen);
    let (recv_mean, recv_frac, by_field, temporal_frac, mean_tau) = w.receptor_summary();
    println!("sensorium       {:.2} senses/cell · {:.0}% sighted · fields[en {} carr {} occ {} tox {}]  (v5/G1b: evolved FREE receptors)",
        recv_mean, recv_frac * 100.0, by_field[0], by_field[1], by_field[2], by_field[3]);
    println!("  temporal      {:.0}% of senses carry memory · mean tau {:.3} (~{:.0}-tick timescale)  (v5/G1b.2: a clock/change-detector?)",
        temporal_frac * 100.0, mean_tau, if mean_tau > 0.0 && mean_tau < 1.0 { 1.0 / (1.0 - mean_tau) } else { 0.0 });
    if let Some(s) = w.history.last() {
        if s.mean_parts > 0.0 || s.bodied_frac > 0.0 {
            println!("morphology      {:.2} parts/body · {:.0}% bodied · mean sensor reach {:.2} tiles  (v6/Stage C: evolved COSTED parts)",
                s.mean_parts, s.bodied_frac * 100.0, s.mean_sensor_range);
        }
    }
    // v6 — individuality-arc baselines (D: monoculture collapse · A: the r-strategist wall)
    let (lin_eff, lin_dom, eco_eff, eco_dom) = w.diversity_summary();
    let lifespan_ratio = w.history.last().map(|s| s.lifespan_ratio).unwrap_or(0.0);
    let mean_death_age = if w.stats.deaths > 0 { w.stats.death_age_sum as f64 / w.stats.deaths as f64 } else { 0.0 };
    let last = w.history.last();
    let (atk_sd, mem_sd, sz_sd) = last.map(|s| (s.attack_std, s.membrane_std, s.size_std)).unwrap_or((0.0, 0.0, 0.0));
    let (br_sd, m_prot) = last.map(|s| (s.brain_std, s.mean_protein)).unwrap_or((0.0, 0.0));
    // RADIATION metric (one ancestor → distinct kinds): genome species count + body-plan/brain σ.
    println!("radiation (D)   species {}  ·  attack σ {:.3}  size σ {:.3}  brain σ {:.2}  (>1 species + σ>0 = ≥2 coexisting body-plans)",
        w.stats.species, atk_sd, sz_sd, br_sd);
    println!("  two-currency  mean protein {:.3}  (diet→brain: brainless autotrophs vs brainy hunters → high brain σ)", m_prot);
    // v6/D body-axis: does SIZE branch into ≥2 body-plans? (the proto-grass vs proto-microbe goal)
    let (szmin, szmax, szbins, szmodes) = w.size_histogram(16);
    let szpeak = szbins.iter().copied().max().unwrap_or(1).max(1);
    let szblocks = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let szbar: String = szbins.iter().map(|&c| szblocks[((c as f64 / szpeak as f64) * 8.0).round() as usize]).collect();
    let size_vals: Vec<f64> = w.cells.iter().filter(|c| c.alive).map(|c| c.genome.size as f64).collect();
    let size_gmm = chronos_core::gmm_bic_k(&size_vals, 3);
    let live_pop = size_vals.len() as u32;
    // v7 (F-15/F-18/D-060) — the split verdict requires the two counters to AGREE and then passes
    // through the VIABILITY FLOORS. Agreement, because GMM-BIC's count rises with sample size
    // (F-18), so one counter alone is not evidence. Floors, because a mode count in a collapsing
    // population is not a polymorphism: seed 7 read ~2.5 morphs at size_std 0.0016 in ~30 cells on
    // its way to extinction. Floors are config-set (`mode_spread_floor` / `mode_pop_floor`); the
    // paper's own rules/ configs carry 0.02 / 100.
    let (size_split, size_veto) = chronos_core::split_verdict(
        szmodes, size_gmm, sz_sd, live_pop, w.cfg.mode_spread_floor, w.cfg.mode_pop_floor);
    println!("  size hist     [{}]  range {:.2}..{:.2} · modes {} · GMM-K {} · valley {:.2}{}  (modes≥2 AND GMM-K≥2, above the viability floors, = a BODY-plan split)",
        szbar, szmin, szmax, szmodes, size_gmm, chronos_core::valley_depth(&szbins),
        if size_split { " ◄ BODY SPLIT".to_string() }
        else if !size_veto.is_empty() { format!(" ◄ NO SPLIT ({})", size_veto) }
        else { String::new() });
    // v7 — Hartigan's dip test (§4.2/§6's named next instrument, now built). Binning-free and
    // skew-proof, so it is the arbiter when valley/GMM disagree. The bootstrap runs on its own
    // fixed-seed RNG, so p is reproducible and the world hash is untouched.
    let (size_dip, size_p) = chronos_core::dip_test(&size_vals, 500);
    println!("  size dip      D {:.4} · p {:.3} · spread {:.4} · pop {}{}  (Hartigan; p<0.05 = unimodality REJECTED)",
        size_dip, size_p, sz_sd, live_pop,
        if !size_veto.is_empty() { format!("  ◄ {}", size_veto) } else { String::new() });
    // v6/D — brain-size DISTRIBUTION: σ can't tell one fat peak from two; the histogram can.
    // "two peaks" is the radiation done-when. Two verdicts, because each alone lies:
    //   · BC (Sarle's) flags ANY skew/heavy tail as "bimodal" (false-positive on one-peak+tail).
    //   · MODES = local maxima separated by a real valley (dip < 0.5× the smaller peak) — the
    //     honest "two KINDS" test. Trust MODES≥2; BC is a secondary hint only.
    let (bmin, bmax, bins, bc) = w.brain_histogram(16);
    let peak = bins.iter().copied().max().unwrap_or(1).max(1);
    let blocks = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let bar: String = bins
        .iter()
        .map(|&c| blocks[((c as f64 / peak as f64) * 8.0).round() as usize])
        .collect();
    let modes = chronos_core::count_modes(&bins);
    let verdict = if modes >= 2 {
        "◄ TWO+ KINDS (real valley)"
    } else if bc > 0.555 {
        "(one peak + tail; BC skew-fooled)"
    } else {
        "(unimodal)"
    };
    let brain_vals: Vec<f64> = w.cells.iter().filter(|c| c.alive).map(|c| c.genome.brain.complexity() as f64).collect();
    let brain_gmm = chronos_core::gmm_bic_k(&brain_vals, 3);
    println!(
        "  brain hist    [{}]  range {}..{} · modes {} · GMM-K {} · valley {:.2} · BC {:.3}  {}",
        bar, bmin, bmax, modes, brain_gmm, chronos_core::valley_depth(&bins), bc, verdict
    );
    let (brain_dip, brain_p) = chronos_core::dip_test(&brain_vals, 500);
    let (_, brain_veto) = chronos_core::split_verdict(
        modes, brain_gmm, br_sd, live_pop, w.cfg.mode_spread_floor, w.cfg.mode_pop_floor);
    println!("  brain dip     D {:.4} · p {:.3} · spread {:.2} · pop {}{}  (Hartigan; BC's false-positive on skew cannot fool this)",
        brain_dip, brain_p, br_sd, live_pop,
        if !brain_veto.is_empty() { format!("  ◄ {}", brain_veto) } else { String::new() });
    // v6/Stage C — the SENSOR body-plan axes: does the costed sensorium branch into ≥2 body-plans?
    // The directional-vs-360 question, counted the SAME rigorous way as size/brain (count_modes +
    // GMM-BIC). Two axes: aperture (cone half-angle in degrees: narrow=telescope vs wide=omni) and
    // range (the evolved costed reach in tiles). Only sighted cells (≥1 active sensor) are counted.
    let mut aper_vals: Vec<f64> = Vec::new();
    let mut range_vals: Vec<f64> = Vec::new();
    for c in w.cells.iter().filter(|c| c.alive) {
        let (mut sa, mut sr, mut ns) = (0.0f64, 0.0f64, 0u32);
        for p in &c.genome.morph.parts {
            if p.active && p.ptype == chronos_core::morph::PT_SENSOR {
                sa += p.aperture as f64 / 65536.0 * 360.0; // half-angle in degrees
                sr += p.range as f64 / 65536.0;            // Q16.16 → tiles
                ns += 1;
            }
        }
        if ns > 0 {
            aper_vals.push(sa / ns as f64);
            range_vals.push(sr / ns as f64);
        }
    }
    if aper_vals.len() >= 8 {
        let blk = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
        let hist = |vals: &[f64], lo: f64, hi: f64, nb: usize| -> Vec<u32> {
            let mut b = vec![0u32; nb];
            let span = (hi - lo).max(1e-9);
            for &v in vals {
                let k = (((v - lo) / span) * nb as f64).floor() as isize;
                b[k.clamp(0, nb as isize - 1) as usize] += 1;
            }
            b
        };
        let abins = hist(&aper_vals, 0.0, 180.0, 16);
        let apeak = abins.iter().copied().max().unwrap_or(1).max(1);
        let abar: String = abins.iter().map(|&c| blk[((c as f64 / apeak as f64) * 8.0).round() as usize]).collect();
        let a_modes = chronos_core::count_modes(&abins);
        let a_gmm = chronos_core::gmm_bic_k(&aper_vals, 3);
        println!("  sensor aper   [{}]  0..180° · modes {} · GMM-K {} · valley {:.2}{}  (narrow=telescope vs wide=360; the directional-vs-omni split)",
            abar, a_modes, a_gmm, chronos_core::valley_depth(&abins),
            if a_modes >= 2 || a_gmm >= 2 { " ◄ SENSOR SPLIT" } else { "" });
        let rmax = range_vals.iter().cloned().fold(0.0f64, f64::max).max(1.0);
        let rbins = hist(&range_vals, 0.0, rmax, 16);
        let rpeak = rbins.iter().copied().max().unwrap_or(1).max(1);
        let rbar: String = rbins.iter().map(|&c| blk[((c as f64 / rpeak as f64) * 8.0).round() as usize]).collect();
        println!("  sensor reach  [{}]  0..{:.1} tiles · modes {} · GMM-K {}  ({} sighted cells; the COSTED extent distribution)",
            rbar, rmax, chronos_core::count_modes(&rbins), chronos_core::gmm_bic_k(&range_vals, 3), aper_vals.len());
    }
    // lineage_eff is COALESCENCE (surviving founders), not radiation — it drifts to 1 regardless of
    // selection. Kept for the mimicry precondition (D-031 needs ≥2 lineage tags), not as the D target.
    println!("coalescence     lineage eff {:.2} / dom {:.0}%  ·  ecotype(behavior) eff {:.2}  (lineage→1 = founder MRCA, expected; NOT the radiation metric)",
        lin_eff, lin_dom * 100.0, eco_eff);
    println!("life-history(A) lifespan ratio {:.4} (mean death age {:.0} / season {})  (≪0.03 = the r-strategist wall, F-8)",
        lifespan_ratio, mean_death_age, w.cfg.year_len);

    // ── v6/D niche-structure microscope (instrument-before-mechanism for the patch-field build) ──
    // These read the world AGNOSTIC to our hypothesis — they can catch the world doing something
    // we did NOT design (route-around, habitat-pile-up, trivial allopatry). Pure observation.
    println!("── niche microscope (patch attribution; today bands World-DNA richness, later {{sun/prey/dead}}) ──");
    for p in w.patch_report() {
        if p.pop == 0 {
            println!("  patch {} {}  · empty", p.type_id, p.label);
            continue;
        }
        println!(
            "  patch {} {}  pop {:>4} · prod {:>3} pred {:>3} scav {:>3} · size {:.2} atk {:.2} brain {:.0} · species_eff {:.1} · brain {}..{} modes {}{}",
            p.type_id, p.label, p.pop, p.producers, p.predators, p.scavengers,
            p.mean_size, p.mean_attack, p.mean_brain, p.species_eff,
            p.brain_lo, p.brain_hi, p.brain_modes,
            if p.brain_modes >= 2 { " ◄ split HERE" } else { "" }
        );
    }
    let (cross_frac, v_cross, v_stay) = w.migration_summary();
    let crosser_flag = if v_stay > 1e-4 && v_cross > 2.0 * v_stay { "  ◄ FAST-CROSSER evolving (barrier routed around?)" } else { "" };
    println!(
        "  migration     {:.0}% crossed patch-type · |v| crossers {:.4} vs stayers {:.4}{}",
        cross_frac * 100.0, v_cross, v_stay, crosser_flag
    );
    let (min_prod, min_pred, pred_at_trough) = w.refuge_viability();
    println!(
        "  refuge test   back-half min producers {} · min predators {} · predators@prey-trough {}  ({})",
        min_prod, min_pred, pred_at_trough,
        if min_pred > 0 { "hunters survived troughs = viable" } else { "hunters crashed = NOT viable (N gardens, not radiation)" }
    );

    println!("world hash      {:016x}", w.hash());

    if let Some(path) = a.csv {
        match write_csv(&path, &w) {
            Ok(_) => println!("\nwrote {} trait samples -> {}", w.history.len(), path),
            Err(e) => eprintln!("could not write csv {}: {}", path, e),
        }
    }

    if let Some(path) = a.save_bank {
        let genomes = w.interesting_genomes(24);
        let mut text = String::new();
        for g in &genomes {
            text.push_str(&g.to_text());
        }
        match std::fs::write(&path, text) {
            Ok(_) => println!("\nsaved {} interesting genomes -> {}", genomes.len(), path),
            Err(e) => eprintln!("could not write {}: {}", path, e),
        }
    }

    if let Some(path) = a.svg_bodies {
        match render_bodies_svg(&w, &path) {
            Ok(n) => println!("\nrendered {} evolved bodies -> {}", n, path),
            Err(e) => eprintln!("could not write svg {}: {}", path, e),
        }
    }
}

/// v6 Stage C — render a gallery of evolved BODIES to a standalone SVG (no deps): each sighted cell
/// as a body circle + its sensor cones (look direction · aperture wedge · costed reach). Cells are
/// sampled across the aperture range so a directional-vs-360 split is visible at a glance. Narrow
/// cones (telescopes) tint amber; wide cones (360 awareness) tint cyan.
fn render_bodies_svg(w: &World, path: &str) -> std::io::Result<usize> {
    use std::f32::consts::TAU;
    // collect sighted cells with a directionality summary (mean aperture in degrees, mean range)
    let mut sighted: Vec<&chronos_core::Cell> = w
        .cells
        .iter()
        .filter(|c| c.alive && c.genome.morph.active_sensors() > 0)
        .collect();
    if sighted.is_empty() {
        return Ok(0);
    }
    let mean_aper = |c: &chronos_core::Cell| -> f32 {
        let (mut s, mut n) = (0.0f32, 0u32);
        for p in &c.genome.morph.parts {
            if p.active && p.ptype == chronos_core::morph::PT_SENSOR {
                s += p.aperture as f32 / 65536.0 * 360.0;
                n += 1;
            }
        }
        if n > 0 { s / n as f32 } else { 0.0 }
    };
    sighted.sort_by(|a, b| mean_aper(a).partial_cmp(&mean_aper(b)).unwrap_or(std::cmp::Ordering::Equal));
    // sample up to 12 evenly across the sorted (narrow→wide) spread
    let want = 12usize.min(sighted.len());
    let picks: Vec<&chronos_core::Cell> = (0..want)
        .map(|k| sighted[k * (sighted.len().saturating_sub(1)) / want.max(1)])
        .collect();

    let (cols, cell) = (4usize, 200.0f32);
    let rows = (want + cols - 1) / cols;
    let (wpx, hpx) = (cols as f32 * cell, rows as f32 * cell + 40.0);
    let mut svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{:.0}' height='{:.0}' viewBox='0 0 {:.0} {:.0}' font-family='monospace'>\n\
         <rect width='100%' height='100%' fill='#0c1018'/>\n\
         <text x='16' y='26' fill='#e8c84a' font-size='18'>Chronos v6 Stage C — evolved bodies (sensor cones): narrow=telescope, wide=360</text>\n",
        wpx, hpx, wpx, hpx
    );
    for (k, c) in picks.iter().enumerate() {
        let (gx, gy) = ((k % cols) as f32 * cell, 40.0 + (k / cols) as f32 * cell);
        let (cx, cy) = (gx + cell / 2.0, gy + cell / 2.0);
        svg.push_str(&format!(
            "<rect x='{:.0}' y='{:.0}' width='{:.0}' height='{:.0}' fill='#11161f' stroke='#222a36'/>\n",
            gx + 4.0, gy + 4.0, cell - 8.0, cell - 8.0
        ));
        let heading = c.genome.morph.heading;
        let scale = 16.0; // px per tile
        for p in &c.genome.morph.parts {
            if !p.active || p.ptype != chronos_core::morph::PT_SENSOR { continue; }
            let reach = (p.range as f32 / 65536.0).min(8.0) * scale;
            if reach <= 1.0 { continue; }
            let look = (p.angle.wrapping_add(heading) as f32 / 65536.0) * TAU;
            let half = (p.aperture as f32 / 65536.0) * TAU;
            let aper_deg = p.aperture as f32 / 65536.0 * 360.0;
            // amber for narrow (directional), cyan for wide (omni)
            let fill = if aper_deg < 45.0 { "#e8a23a" } else { "#39c5d6" };
            let (x0, y0) = (cx + reach * (look - half).cos(), cy + reach * (look - half).sin());
            let (x1, y1) = (cx + reach * look.cos(), cy + reach * look.sin());
            let (x2, y2) = (cx + reach * (look + half).cos(), cy + reach * (look + half).sin());
            svg.push_str(&format!(
                "<polygon points='{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}' fill='{}' fill-opacity='0.22' stroke='{}' stroke-opacity='0.7' stroke-width='1'/>\n",
                cx, cy, x0, y0, x1, y1, x2, y2, fill, fill
            ));
        }
        // the body
        let br = (c.genome.size * 7.0).max(4.0);
        svg.push_str(&format!(
            "<circle cx='{:.1}' cy='{:.1}' r='{:.1}' fill='#dfe6f0'/>\n",
            cx, cy, br
        ));
        svg.push_str(&format!(
            "<text x='{:.0}' y='{:.0}' fill='#8b97a8' font-size='11'>{} sensors · aper {:.0}°</text>\n",
            gx + 12.0, gy + cell - 14.0, c.genome.morph.active_sensors(), mean_aper(c)
        ));
    }
    svg.push_str("</svg>\n");
    std::fs::write(path, svg)?;
    Ok(picks.len())
}
