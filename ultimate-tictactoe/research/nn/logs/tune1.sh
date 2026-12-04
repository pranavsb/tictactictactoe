for c in "1.0,0.2,1.0" "2.5,0.2,1.0" "4.0,0.2,1.0" "2.5,0.0,1.0" "2.5,0.2,1.5"; do
  ./target/release/arena --a net:data/interim/net_lr5.f32,$c --b solver --openings 30 --ms 100 --par 2 --seed 5 2>/dev/null | grep SUMMARY
done
