//! Train the 199-256-32-32 value+policy MLP on our own labelled positions.
//!
//! train --data DIR --prefix r1[,r2] --out data/net.f32 [--epochs 20]
//!       [--batch 1024] [--lr 0.002] [--wd 1e-4] [--lambda 0.75] [--vcoef 1.0]
//!       [--threads 48] [--seed 1] [--max N]
//! Validation: every record whose game id % 20 == 0 (5%, split by game).
//! Writes the best-on-validation net as f32, plus .f16 and .i8 copies,
//! and a CSV loss curve to <out>.csv.
use std::io::Write;
use std::time::Instant;
use uttt_nn::data::{load_dir, Record};
use uttt_nn::game::Rng;
use uttt_nn::net::Net;
use uttt_nn::train::{add_scaled, backward, evaluate, init, sample, zero, Adam, Metrics, Sample};

fn arg<T: std::str::FromStr>(args: &[String], k: &str, d: T) -> T {
    args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(d)
}

fn fmt(m: &Metrics) -> String {
    format!(
        "vmse {:.4} vmse_z {:.4} vacc_z {:.3} vacc_t {:.3} ploss {:.4} (target entropy {:.4}) top1 {:.3}",
        m.vmse, m.vmse_z, m.vacc_z, m.vacc_q, m.ploss, m.entropy, m.top1
    )
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir: String = arg(&args, "--data", "data/r1".to_string());
    let prefixes: String = arg(&args, "--prefix", "r1".to_string());
    let out: String = arg(&args, "--out", "data/net.f32".to_string());
    let epochs: usize = arg(&args, "--epochs", 20);
    let batch: usize = arg(&args, "--batch", 1024);
    let lr0: f32 = arg(&args, "--lr", 0.002);
    let wd: f32 = arg(&args, "--wd", 1e-4);
    let lambda: f32 = arg(&args, "--lambda", 0.75);
    let vcoef: f32 = arg(&args, "--vcoef", 1.0);
    let threads: usize = arg(&args, "--threads", 48);
    let seed: u64 = arg(&args, "--seed", 1);
    let max: usize = arg(&args, "--max", usize::MAX);
    let init_from: String = arg(&args, "--init", String::new());

    let t0 = Instant::now();
    let mut recs: Vec<Record> = Vec::new();
    // Each entry is "prefix" (read from --data) or "dir:prefix".
    for p in prefixes.split(',') {
        let (d, pre) = match p.split_once(':') {
            Some((d, pre)) => (d.to_string(), pre),
            None => (dir.clone(), p),
        };
        recs.extend(load_dir(&d, pre));
    }
    recs.truncate(max);
    let (val_r, train_r): (Vec<Record>, Vec<Record>) = recs.into_iter().partition(|r| r.game % 20 == 0);
    let val: Vec<Sample> = val_r.iter().map(|r| sample(r, 0, lambda)).collect();
    let mut rng = Rng::new(seed);
    let train_probe: Vec<Sample> =
        (0..20_000.min(train_r.len())).map(|_| sample(&train_r[rng.below(train_r.len())], 0, lambda)).collect();
    eprintln!(
        "loaded train {} val {} positions in {:.1}s; threads {threads} batch {batch} epochs {epochs} lr {lr0} wd {wd} lambda {lambda} vcoef {vcoef}",
        train_r.len(),
        val.len(),
        t0.elapsed().as_secs_f64()
    );

    let mut net = if init_from.is_empty() { init(seed) } else { Net::load(&init_from) };
    let mut adam = Adam::new();
    let steps_per_epoch = train_r.len() / batch;
    let total = steps_per_epoch * epochs;
    let warm = 300.min(total / 10).max(1);
    let mut grads: Vec<Net> = (0..threads).map(|_| Net::zeros()).collect();
    let mut gsum = Net::zeros();
    let mut csv = std::fs::File::create(format!("{out}.csv")).unwrap();
    writeln!(csv, "epoch,lr,train_vmse,train_ploss,val_vmse,val_vmse_z,val_vacc_z,val_vacc_t,val_ploss,val_top1,probe_vmse,probe_ploss,probe_top1,secs").unwrap();
    let m0 = evaluate(&net, &val);
    eprintln!("epoch 0 val {}", fmt(&m0));
    let mut best = f64::MAX;
    let mut step = 0usize;
    let mut idx: Vec<usize> = (0..train_r.len()).collect();
    for ep in 1..=epochs {
        for i in (1..idx.len()).rev() {
            idx.swap(i, rng.below(i + 1));
        }
        let (mut tv, mut tp, mut tn) = (0f64, 0f64, 0usize);
        let mut lr = 0.0;
        for bi in 0..steps_per_epoch {
            let ids = &idx[bi * batch..(bi + 1) * batch];
            lr = if step < warm {
                lr0 * (step + 1) as f32 / warm as f32
            } else {
                let x = (step - warm) as f32 / (total - warm).max(1) as f32;
                lr0 * (0.02 + 0.98 * 0.5 * (1.0 + (std::f32::consts::PI * x).cos()))
            };
            let chunk = batch.div_ceil(threads);
            let syms: Vec<usize> = ids.iter().map(|_| rng.below(8)).collect();
            let parts: Vec<(f64, f64)> = std::thread::scope(|sc| {
                let hs: Vec<_> = grads
                    .iter_mut()
                    .enumerate()
                    .map(|(t, g)| {
                        let (net, train_r, syms) = (&net, &train_r, &syms);
                        sc.spawn(move || {
                            zero(g);
                            let (mut v, mut p) = (0f64, 0f64);
                            let lo = (t * chunk).min(ids.len());
                            let hi = ((t + 1) * chunk).min(ids.len());
                            for k in lo..hi {
                                let s = sample(&train_r[ids[k]], syms[k], lambda);
                                let l = backward(net, &s, vcoef, g);
                                v += l.vloss;
                                p += l.ploss;
                            }
                            (v, p)
                        })
                    })
                    .collect();
                hs.into_iter().map(|h| h.join().unwrap()).collect()
            });
            for (v, p) in parts {
                tv += v;
                tp += p;
            }
            tn += ids.len();
            zero(&mut gsum);
            for g in &grads {
                add_scaled(&mut gsum, g, 1.0 / batch as f32);
            }
            adam.step(&mut net, &gsum, lr, wd);
            step += 1;
        }
        let m = evaluate(&net, &val);
        let pr = evaluate(&net, &train_probe);
        let secs = t0.elapsed().as_secs_f64();
        eprintln!(
            "epoch {ep} lr {lr:.5} train(aug) vmse {:.4} ploss {:.4} | val {} | probe vmse {:.4} ploss {:.4} top1 {:.3} | {secs:.0}s",
            tv / tn as f64,
            tp / tn as f64,
            fmt(&m),
            pr.vmse,
            pr.ploss,
            pr.top1
        );
        writeln!(
            csv,
            "{ep},{lr},{:.5},{:.5},{:.5},{:.5},{:.4},{:.4},{:.5},{:.4},{:.5},{:.5},{:.4},{secs:.0}",
            tv / tn as f64,
            tp / tn as f64,
            m.vmse,
            m.vmse_z,
            m.vacc_z,
            m.vacc_q,
            m.ploss,
            m.top1,
            pr.vmse,
            pr.ploss,
            pr.top1
        )
        .unwrap();
        let score = vcoef as f64 * m.vmse + m.ploss;
        if score < best {
            best = score;
            std::fs::write(&out, net.to_bytes(0)).unwrap();
            std::fs::write(out.replace(".f32", ".f16"), net.to_bytes(1)).unwrap();
            std::fs::write(out.replace(".f32", ".i8"), net.to_bytes(2)).unwrap();
        }
    }
    let fin = Net::load(&out);
    eprintln!("best val: {}", fmt(&evaluate(&fin, &val)));
    eprintln!("best val, f16 weights: {}", fmt(&evaluate(&Net::load(&out.replace(".f32", ".f16")), &val)));
    eprintln!("best val, int8 weights: {}", fmt(&evaluate(&Net::load(&out.replace(".f32", ".i8")), &val)));
    eprintln!("DONE {:.0}s", t0.elapsed().as_secs_f64());
}
