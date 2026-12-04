# Tuning (2 threads, while gen runs on 46). Not the test.
./target/release/train --data data/r1 --prefix r1 --out data/interim/net_640k.f32 --epochs 16 --threads 2 --lr 0.005 --max 640000 > logs/train_interim_640k.log 2>&1
for c in "0.7,0.2,1.0" "1.0,0.2,1.0" "1.5,0.2,1.0" "1.0,0.1,1.0" "1.0,0.3,1.0"; do
  ./target/release/arena --a net:data/interim/net_640k.f32,$c --b solver --openings 100 --ms 100 --par 2 --seed 11 2>/dev/null | grep SUMMARY
done
