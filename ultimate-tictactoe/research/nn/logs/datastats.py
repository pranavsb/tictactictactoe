import glob, struct, collections
z=collections.Counter(); pr=collections.Counter(); plies=[]; games={}; qs=[]
n=0
for f in sorted(glob.glob('data/r1/r1_*.bin')):
    d=open(f,'rb').read()
    for i in range(0,len(d)//218*218,218):
        r=d[i:i+218]; n+=1
        zz=struct.unpack('b',r[45:46])[0]; p=struct.unpack('b',r[46:47])[0]
        q=struct.unpack('<f',r[47:51])[0]; g=struct.unpack('<I',r[213:217])[0]
        z[zz]+=1; pr[p]+=1; plies.append(r[217]); qs.append(q)
        games[g]=(zz, r[43])  # z from side-to-move; turn
print('records',n,'games',len(games))
print('z (side to move):',dict(z)); print('label proven:',dict(pr))
plies.sort(); print('ply min/median/max',plies[0],plies[len(plies)//2],plies[-1])
# game result from X view
res=collections.Counter()
for g,(zz,t) in games.items():
    x = zz if t==0 else -zz
    res['X' if x==1 else 'O' if x==-1 else 'draw']+=1
print('game results:',dict(res))
print('|q|>=0.5 frac', sum(abs(q)>=0.5 for q in qs)/n)
