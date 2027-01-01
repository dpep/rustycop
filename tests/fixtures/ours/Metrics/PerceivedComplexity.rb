#--- {"config": {"Max": 0}}
def a; b; end
def a; if b then c end; end
def a; if b then c else d end; end
def a; if b then c elsif d then e else f end; end
def a; if b then c elsif d then e end; end
def a; b ? c : d; end
def a; b unless c; end
def a; unless b then c else d end; end
def a; while b do c end; end
def a; until b do c end; end
def a; for b in c do d end; end
def a; b rescue c; end
def a; b && c || d; end
def a; b ||= c; end
def a; b &&= c; end
def a; b.map { c }; end
def a; b.foo { c }; end
def a; b.map(&:c); end
def a(b); b&.c; b&.d; end
#--- {"config": {"Max": 0}}
# A `case` counts less with a value to compare with.
def a; case b when 1 then c end; end
def a; case b when 1 then c else d end; end
def a; case b when 1 then c when 2 then d when 3 then e end; end
def a; case b when 1 then c when 2 then d when 3 then e else f end; end
def a; case b when 1 then 1 when 2 then 2 when 3 then 3 when 4 then 4 when 5 then 5 when 6 then 6 end; end
def a; case when b then c end; end
def a; case when b then c else d end; end
def a; case when b then c when d then e else f end; end
#--- {"config": {"Max": 0}}
def a; case b; in 1 then c end; end
def a; case b; in 1 then c; in 2 then d; in 3 then e end; end
def a; case b; in 1 then c; in 2 then d; in 3 then e else f end; end
def a; case b; in A then c; in B then d; in "x" then e; in nil then f; in :y then g end; end
def a; case b; in [1] then c; in {d: 1} then e end; end
def a; case b; in x then c; in _ then e end; end
def a; case b; in 1 if z then c; in A unless z then e end; end
def a; case b; in 1 | 2 then c; in 1..2 then e end; end
#---
def a; 1 if b; 2 if b; 3 if b; 4 if b; 5 if b; 6 if b; 7 if b; end
def a; 1 if b; 2 if b; 3 if b; 4 if b; 5 if b; 6 if b; 7 if b; 8 if b; end
