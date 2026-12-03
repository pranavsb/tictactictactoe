# Source: https://arxiv.org/pdf/2006.02353 (extracted text)

arXiv:2006.02353v2  [cs.GT]  6 Jun 2020
At Most 43 Moves, At Least 29
Optimal Strategies and Bounds for Ultimate Tic-Tac-Toe
Guillaume Bertholon, Rémi Géraud–Stewart, Axel Kugelmann, Théo Lenoir,
and David Naccache
Département d’informatique de l’ÉNS, École normale supérieure,
CNRS, PSL Research University, Paris, France
first_name.family_name@ens.fr
Abstract. Ultimate Tic-Tac-Toe is a variant of the well known tic-tac-
toe (noughts and crosses) board game. Two players compete to win three
aligned “ﬁelds”, each of them being a tic-tac-toe game. Each move deter-
mines which ﬁeld the next player must play in.
We show that there exist a winning strategy for the ﬁrst player, and
therefore that there exist an optimal winning strategy taking at most
43 moves; that the second player can hold on at least 29 rounds; and
identify any optimal strategy’s ﬁrst two moves.
1 Introduction
Ultimate1 Tic-Tac-Toe (U3T) is a two-player zero-sum game with perfect infor-
mation. U3T is played on a board containing 9 ﬁelds arranged in a 3 × 3 grid.
The nine ﬁelds are indexed from 0 to 8 as shown in Figure 1. Each ﬁeld itself is
further divided into 3 × 3 = 9 spots. Spots are also indexed from 0 to 8 using
the same indexing system. In other words, the board contains 81 spots uniquely
identiﬁed as (i, j), where i is the ﬁeld and j the spot.
0 1 2
3 4 5
6 7 8
(5, 0) (5, 1) (5, 2)
(5, 3) (5, 4) (5, 5)
(5, 6) (5, 7) (5, 8)
Fig. 1. Indexing for ﬁelds and spots. The board has 9 ﬁelds (left). Each ﬁeld contains
9 spots, and we write (i, j) for the j-th spot of the i-th ﬁeld (right).
1 The game is also known as super or meta tic-tac-toe, we chose to follow what seems
to be the most common denomination.
Players alternately place one mark in a free spot, in a ﬁeld determined accord-
ing to the rules explained below which we call the active ﬁeld. By convention,
the ﬁrst player (Xavier ) uses X marks and the second (Olivia) uses O marks2.
The active ﬁeld is constrained by the previous player’s move:
– If the previous player’s move was (i, j), and there are free spots in ﬁeld j,
then the active ﬁeld is j;
– If the previous player’s move was (i, j), and there are no free spots in ﬁeld
j, then the current player can freely chose the active ﬁeld. The same applies
if there is no previous move (beginning of the game).
When a player aligns three of their marks (in line, column or diagonal fashion)
in a ﬁeld we say they win that ﬁeld. Any further action in that ﬁeld will not
change this status and is it not possible to win an already won ﬁeld. When a
player aligns three won ﬁelds (in line, column, or diagonal fashion) they win the
game. It may happen that a ﬁeld is ﬁlled without any player winning it, in which
case we say it is a draw. Similarly, the full board may be ﬁlled without a winner
for the game.
By design, there are at most 81 moves in a game of U3T. Figure 2 shows an
example ongoing game where the ﬁrst move, by Xavier, was (4, 4) in the center
of the board. Next move is Olivia’s in the ﬁeld 0 (top-left corner of the board).
O11 X14
O5 X12
X2 O15
X10 O1 O13
X0
X6
X16 X4
O9
O7 X8 O3
Fig. 2. Example of a U3T board, Xavier has won the ﬁeld 0. Last move was X16 and it
is now Olivia’s turn to play, in the active ﬁeld 0. Note that although Olivia can align
three O in this ﬁeld, this ﬁeld has already been won by Xavier and such a move would
therefore have no eﬀect.
2 The players’ initials remind the marks X,O.
2
2 A winning strategy for Xavier
In conventional tic-tac-toe, the ﬁrst player cannot lose if they play perfectly. If
the second player also plays perfectly, then the game ends in a draw. In U3T
the situation is diﬀerent and the ﬁrst player has a simple winning strategy. Such
a strategy seems to have been known before3 but to the best of the authors’
knowledge it is the ﬁrst time that such a strategy is formally described, analysed,
and shown to always succeed. Several results are known about the structure of
winning U3T strategies [GJ16]. Xavier’s winning strategy has three phases: an
opening, a middlegame, and an endgame.
2.1 Opening
1. First move: play (4, 4) (centre spot of the centre ﬁeld). Olivia is therefore
constrained to play in the central ﬁeld, say (4, j).
2. Next seven moves: Xavier plays (j, 4) (centre spot of the ﬁeld j). Olivia must
again play in the central ﬁeld.
3. After Olivia played her eighth move, the middle ﬁeld is full as in Figure 3,
and it is Xavier’s turn.
X X
O O O
X O X O X
O O O
X X X
Fig. 3. Typical board after 16 turns using the winning strategy. It is Xavier’s turn.
2.2 Middlegame
It is now Xavier’s turn, and one ﬁeld hasn’t been played yet. We assume that
ﬁeld to be ﬁeld 0 (the proof is similar if another ﬁeld is chosen).
1. Xavier plays (0, 0), forcing Olivia to play in ﬁeld 0:
(a) If Olivia plays (0, k) with k ∈ {1, 2, 3, 5, 6, 7} then Xavier plays (k, 0),
forcing Olivia back to ﬁeld 0;
3 We found an implementation dating before 2013: https://tinyurl.com/ULTTT.
3
(b) If Olivia plays (0, k) with k ∈ {4, 8}, then Xavier plays (8, 0). Indeed this
is possible because ﬁeld 4 is full and Xavier can choose 8 as the active
ﬁeld. If Xavier has already played this position, then (8, 8) is played
instead, and the middlegame phase is over.
Observe that Xavier cannot be sent twice from the ﬁeld 0 to the same ﬁeld,
and all the spots Xavier might want to use are free at the beginning of the
strategy.
The game is not over yet: there is at most one ﬁeld with three X s (ﬁeld 8),
and Olivia has only played in two ﬁelds. Moreover, since there is a ﬁnite number
of spots in the ﬁrst ﬁeld, we know that after at most 17 turns, we are in the
situation where Xavier plays (8, 8). Therefore Xavier wins ﬁeld 8 after at most
17 turns. The situation is analoguous to that of Figure 4.
X O X
O O X X
O
X O O O
X O X O X
O O O
X
X X X
X
Fig. 4. Typical board after 25 turns into the winning strategy.
2.3 Endgame
Now the last step of the strategy: whichever ﬁeld k is active, when it is Xavier’s
turn, if (k, 0) can be played then it is played; otherwise (k, 8) is played. Eventu-
ally, Xavier wins.
3 Strategy analysis
Consider the following properties:
– P1 For all i in A := {1, 2, 3, 5, 6, 7} if (i, 0) and (i, 8) are taken by Xavier,
then both (0, i) and (8, i) are taken by Olivia. Note that in this case, Xavier
has won ﬁeld i, because he has already taken (i, 4) at the beginning of the
game.
4
X O O X X
O O O X X
O O O X X
X O O O X
X O X O X
X O O O X
X X X O O
X X O X O
X X O O X
Fig. 5. The grid after the endgame. Players may keep playing after Xavier wins the
game.
– P2 ∀i ∈ A, if only one of (i, 0), (i, 8) is taken by Xavier it is (i, 0), and only
one of (0, i) and (8, i) are taken by Olivia, and if it is in ﬁeld 8, then Olivia
plays in ﬁeld 0.
– P3: ∀i ∈ A, if neither (i, 0) nor (i, 8) are taken by Xavier, then neither (0, i)
nor (8, i) are taken by Olivia
– P4: Olivia must play in either ﬁeld 0 or 8, and the ﬁeld where she plays is
not full. Assuming P1, the ﬁelds 0 and 8 cannot be full at the same time
before the game ends (if both ﬁeld 0 and 8 are full, Xavier has won ﬁelds
1,2,3,5,6,7 and 8 creating a winning situation with ﬁelds 2,5 and 8)
– P5: Olivia plays in ﬁeld 0 if and only if there exists a unique j ∈ A such that
(8, j) is taken by Olivia but (0, j) is not. If Olivia is in ﬁeld 8 there exist no
j ∈ A such that (8, j) is taken by Olivia but (0, j) is not.
We say that i veriﬁes P5 if i ∈ A and (8, i) is taken by Olivia but (0, i) is
not. P5 means Olivia plays in ﬁeld 0 if and only if there exists a unique i ∈ A
such that i veriﬁes P5, and Olivia plays in ﬁeld 8 if and only if no i ∈ A
veriﬁes P5.
– P6: Olivia has only played in ﬁelds 0, 4, 8 and Xavier has not played in (0, i)
and (8, i) ∀i ∈ A.
Lemma 1. Properties P1–P6 hold at the beginning of the endgame phase.
Proof. At the beginning of the endgame phase, for every i ∈ A, (8, i) is empty.
Moreover, if (0, i) is taken by Olivia, then Xavier has already taken (i, 0). This
conﬁrms that P1, P2 and P3 hold at the beginning of the endgame phase. Simi-
larly, Olivia must play in ﬁeld 8, which isn’t full, thus P4 and P5 hold. Finally,
P6 is also veriﬁed by design of the middlegame phase. □
Lemma 2. If the properties P1–P6 hold and it is Xavier’s turn, then they hold
at the next round.
Proof. Assume that the properties are true. We exhaust the possibilities:
5
– If Olivia must play in ﬁeld 0, and plays in spot i, then we have i ∈ A since
spots 0, 4, 8 are already taken (cf. middlegame). By hypothesis of induction,
(i, 0) or (i, 8) is empty.
• If (i, 0) is empty, then Xavier plays in this spot.
Let’s prove P1, P2 and P3: The properties hold for all for all j ∈ A except
for i because no concerned spot was taken. Moreover, by induction with
P2, P3 and P6, we know that (0, i), (8, i), (i, 0) and (i, 8) were empty
before the round. At the end of the round, only one spot is taken by
Xavier in ﬁeld i, and it is (i, 0). (0, i) has been taken by Olivia, and (8, i)
is still empty. All in all, P1, P2 and P3 are veriﬁed at the end of the round.
Here is the proof for P4 and P5: By induction on P5 there is a unique
j ∈ A that veriﬁes P5 at the beginning of the round. We have j ⁄= i,
because we have shown above that (8, i) is empty at the beginning of the
round. Moreover, i does not verify P5 at the end of the round either. Since
only the situation of i could have changed during the round regarding
P5, the property is still veriﬁed at the end of the round (because only
j veriﬁes P5 at this point). As a corollary, ﬁeld 0 (where Olivia has to
play next round) is not full as (0, j) is empty. This gives P4 at the end
of the round.
• If (i, 0) is already taken, by P1, (i, 8) is empty. Indeed, at the beginning
of the round, the situation is either the one described in P2 or P3 (be-
cause (0, i) is empty), in both of which (i, 8) is empty.
Thus i veriﬁes P5 at the beginning of the round (and is the only one to
do so by deﬁnition of P5). Xavier plays in (i, 8).
Since at the end of the step (0, j), (8, j) are taken by Olivia, (j, 0) and
(j, 8) by Xavier we have P1, P2 and P3 veriﬁed for i at the end of the
round. P1, P2 and P3 remain true for other elements of A, because the
spots concerned didn’t change during the round.
P5 is a simple conclusion from the unicity of j at the last step, i.e. if one
i veriﬁes P5,it must be j (otherwise this i would have veriﬁed P5 at the
last step), and since j does not verify P5, P5 is proved.
With this established, ﬁeld 8 is full only if ﬁeld 0 is also full. If this is
the case, the game has ended. Else, P4 is veriﬁed.
– If Olivia must play in ﬁeld 8, and decides to play in spot i with i ∈ A (spots
0, 4 and 8 are already taken in this ﬁeld, so Olivia has to do this choice)
• If (i, 0) is empty then Xavier plays in (i, 0).
One can see that if some j ∈ A veriﬁes P5 at the end of the round,
then if j ⁄= i, it veriﬁed P5 at the step before, which is contradictory by
induction hypothesis. By induction on P2, P3 and P6, at the beginning
6
of the round, (i, 0), (i, 8), (0, i) and (8, i) are empty, and thus at the end
of the round, (i, 0) is taken by Xavier, (8, i) is taken by Olivia and the
two others are still empty, thus i veriﬁes P5, and this proves P5. P4 is
trivial as (0, i) is empty.
P1, P2 and P3 hold for every j ⁄= i, j ∈ A by induction (because the
situation did not change), and also for i (we proved above that we are
in the situation of P1).
• If (i, 0) is not free, then (i, 8) must be free because P1,P2 and P3 are ver-
iﬁed at the beginning of the round. That ensures we are in the situation
described by P2 before Olivia plays, that is (i, 0) and (0, i) are taken,
and (i, 8) and (8, i) are free. According to the strategy, Xavier plays in
(i, 8).
At the end of the round, P1, P2 and P3 hold. Indeed the situation is
the one described in P1 for i. Indeed, spots (i, 0) and (i, 8) are taken by
Xavier and spots (0, i) and (8, i) are taken by Olivia. For j ⁄= i, j ∈ A,
nothing changed during the round, so j does not bring a contradiction
to P1, P2 or P3.
P4 also holds because Olivia was sent in ﬁeld 8. If the ﬁeld is full, the
game is ﬁnished because P1 is veriﬁed, and the proof ends.
Note that i does not verify P5 because (0, i) is taken, and by induction
on P5, no other j ∈ A veriﬁes P5 either. This proves P5 at the end of
the round.
Finally, in all cases, P6 holds trivially at the end of the round. □
Corollary 1. Following the strategy described above, properties P1–P6 hold as
long as Xavier does not win the game. If Xavier does not win, we can construct
an inﬁnite sequence of rounds. Since the game terminates in at most 81 moves,
this is impossible, and therefore Xavier eventually wins the game.
4 Results on an optimal winning strategy
4.1 Upper bound
Lemma 3. An optimal winning strategy for Xavier takes at most 43 moves.
Proof. We have shown that the strategy described in Section 2 is winning, we
just need to show that it takes at most 43 moves, and therefore that any optimal
strategy takes at most 43 moves.
Indeed, at turn 43 only one cross X is missing in some ﬁeld h with h ∈
A. Thus, if Olivia sent Xavier in ﬁeld 0 at the end of the opening, either the
line composed of ﬁeld 6,7,8 or the column composed of ﬁeld 2,5,8 is won by
7
Xavier. Similarly, if Olivia plays every spot before the spot 8 in ﬁeld 0 during
middlegame, and then plays every spot except 5 and 7 in ﬁeld 8, and then plays
(8, 5), she loses in 43 turns. On the other hand, if Olivia sent Xavier in ﬁeld 1
at the end of the opening, either the line composed of ﬁeld 0,3,6 or the column
composed of ﬁeld 2,5,8 is won by Xavier. If Olivia plays every spot before the
spot 7 in ﬁeld 1 during middlegame, and then plays every spot except 6 and 8
in ﬁeld 8, and then plays (7, 6), she loses in 43 turns. In each case, after 43 turns
Xavier has won. □
Remark 1. It seems that our winning strategy hinges on Xavier winning ﬁeld 4,
which essentially makes the opening sequence the bottleneck.
4.2 Lower bound
Lemma 4. Olivia can resist Xavier’s optimal strategy for at least 29 rounds.
We show this by providing an explicit strategy for Olivia, which ensures she
does not lose before turn 29. The strategy, which we call LBS, is as follows:
when Olivia plays in ﬁeld j, she chooses the spot i where she plays in this order:
1. If Olivia is the ﬁrst to play in ﬁeld j, she chooses i = j.
2. Otherwise, Xavier already has a X in ﬁeld j4. Olivia chooses i such that there
is no X in ﬁeld i and (j, i) is free. If no such i exists, she picks i at random
among the free spots.
If Olivia is sent in a ﬁeld that is already full, she plays in a random ﬁeld j
according to the strategy above.
Lemma 5. At turn 18 (that is after Xavier and Olivia play 9 moves), if Olivia
plays the LBS strategy, there is one and only one X in each ﬁeld.
Proof (of Lemma 5). Suppose that at turn 18, there exists a ﬁeld j where there
are no X 5. Then, Olivia did not play in ﬁeld j either before turn 18, else she
would have sent Xavier in ﬁeld j at turn 17 or before. It follows that in every
ﬁeld, spot j was free before turn 17.
Moreover, at turn 17, Xavier had 9 X in 8 ﬁelds, so one ﬁeld has at least
2 X . Let k be such a ﬁeld. At some point in the game, before turn 17, Olivia
sent Xavier in ﬁeld k, but there already was an X in this ﬁeld. However, Olivia
could play in spot j (because it was free for every ﬁeld at this moment) and send
Xavier to a ﬁeld where there is no X .
That means Olivia did not follow the LBS strategy at some point in the
game, so there is a contradiction. □
4 Note that if Xavier was not the ﬁrst to play in ﬁeld j, then Olivia was, and decided
to send Xavier back to ﬁeld j.
5 Note that this claim is the exact contradiction of the assumption of the theorem,
because there are 9 X in the grid at turn 18
8
Remark 2. This proof can easily be adapted to account for the situation where
some ﬁelds are full (let E be the set of these ﬁelds) and all other ﬁelds have
exactly the spots of E taken. If there are α full ﬁelds, let β = 9 − α be the
number of “free” ﬁelds. Then Olivia can force Xavier to play exactly one X in
the β “free” ﬁelds for his next β turns.
Proof (of Lemma 4). By Lemma 5, after 18 turns, there is exactly one X in each
ﬁeld. To win, Xavier needs to win 3 ﬁelds, in which at least 3 X are required.
That means Xavier has to play at least 6 times after turn 18. As a result, Xavier
can not win before turn 29. □
4.3 Optimal strategy’s ﬁrst two moves
We call the nine spots (i, i) on the board doubles.
Lemma 6. Xavier’s optimal strategy’s ﬁrst move is a double.
Proof. The idea of the proof is that if the ﬁrst move of Xavier is not a double,
Olivia can force Xavier’s moves between two ﬁelds, which ensures Xavier doesn’t
win, for long enough.
Suppose that the ﬁrst move of Xavier is (i, j) with i ⁄= j. Then Olivia plays
in (j, j). Now Olivia uses a strategy similar to the one used by Xavier with ﬁeld
j as ﬁeld 0 and ﬁeld j as ﬁeld 8: wherever Olivia get sent, if she can play in spot
j she does so, otherwise she plays in spot i. This process ends when ﬁelds i and
j are full.
Since the strategy is essentially identical to Xavier’s endgame in the strategy
described in Section 2, it will not be detailed further here.
There are 16 X and 16 O played, and Xavier can play wherever he wants.
Now Olivia can reuse the LBS which will guarantee that during the 14 next
turns, Xavier will have at most one X in each ﬁeld except ﬁelds i and j.
Thus after 46 turns, X has not won the game. Therefore by Lemma 3 Xavier’s
strategy cannot be optimal. □
An illustration of Olivia’s strategy is given in Figure 6.
Lemma 7. If Olivia ﬁrst move is (i, j), then Xavier must play (j, i)
Proof. Let (i, i) be Xavier’s ﬁrst move, that Olivia plays (i, j) and that the
Xavier’s second move is (j, k) with k ⁄= i. In a ﬁrst time, let’s assume k ⁄= j.
Olivia has a strategy to block Xavier in ﬁelds k and i, similar to the one
described in the previous proof. Wherever Olivia get sent, if she can play in spot
k she does so otherwise she plays in spot i. This process will end with ﬁeld i and
ﬁeld j full, (the only diﬀerence with the previous proof is the case of spot (k, j)
and spots (i, k) and (k, i).
There are 15 X and 15 O played, and Xavier can play wherever he wants.
Now Olivia can reuse the LBS which will guarantee that during the 14 next
turns, Xavier will have at most two X in each ﬁeld except ﬁelds i and j.
9
O X X O O
X X X
X X X O O
O O O
O O O
O O X X X
X X X
O O X X O
Fig. 6. Assume that Xavier’s ﬁrst move was (0, 8)X , then by following the strategy of
Lemma 6 Olivia ensures that Xavier doesn’t win the game for at least 46 turns.
Thus after 44 turns, X has not won the game: by Lemma 3 Xavier’s strategy
is not optimal.
Finally, if k = j then Olivia can reuse the strategy described in the previous
proof (with i, j as given), ensuring that Xavier doesn’t win in less than 46 steps,
which shows that Xavier’s strategy is not optimal either □
Figure 7 shows a typical board after this strategy has been used, for i = 0 and
j = 4 and k = 8.
X X X O O
X O X
X X O O O
O O O
O X O
O O X X X
X X X
O O X X O
Fig. 7. A typical board following the strategy of Lemma 7 if the moves were
(0, 0)X , (0, 4)O, (4, 8)X .
5 Conclusion
We described a winning strategy for the ﬁrst player that wins in at most 43
moves, and a strategy for the second player that doesn’t lose for at least 29 moves.
10
Thus unlike the standard game of tic-tac-toe the ﬁrst player has a substantial
advantage: he wins even against a perfect adversary as long as he doesn’t make a
mistake. Our strategies, for both players, may in turn help design more eﬃcient
AI players for this game beating the constructions from [Sis16, CDX18].
References
CDX18. Phil Chen, Jesse Doan, and Edward Xu. AI Agents for Ultimate Tic-Tac-Toe.
2018.
GJ16. Whitney George and Janine E Janoski. Group Actions on Winning Games of
Super Tic-Tac-Toe. arXiv preprint arXiv:1606.04779, 2016.
Sis16. Subrahmanya Srivathsava Sista. Adversarial Game Playing Using Monte
Carlo Tree Search. PhD thesis, University of Cincinnati, 2016.
11