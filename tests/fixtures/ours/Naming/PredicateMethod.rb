#---
def a; b == 1; end
def a; b.c?; end
def a; !b; end
def a; true; end
def a; b.infinite?; end
def a; b; end
def a; super; end
def a; return true if b; c; end
def a; return true if b; super; end
def a; return if b; true; end
def a; return 1, 2 if b; true; end
def a; end
def initialize; true; end
def call; true; end
def ==(other); true; end
def a!; true; end
def self.a; true; end
def a; b == 1 && c == 2; end
def a; b == 1 && c; end
def a; b = (c == 1); end
#---
def a?; 1; end
def a?; nil; end
def a?; "b"; end
def a?; b; end
def a?; return 1 if b; true; end
def a?; return 1 if b; c; end
def a?; return; end
def a?; return []; end
def a?; return 1, 2; end
def a?; super; end
def a?; b { 1 }; end
#---
# Branches.
def a; if b then true else false end; end
def a; if b then true end; end
def a; true if b; end
def a; true unless b; end
def a; b ? true : c == 1; end
def a; if b then true elsif c then false else true end; end
def a; if b then true elsif c then false end; end
def a; case b when 1 then true else false end; end
def a; case b when 1 then true end; end
def a; case b; in 1 then true; else false end; end
def a; case b; in 1 then true; end; end
def a; while b do true end; end
def a; while b do end; end
def a; if b then else true end; end
def a?; if b then 1 end; end
def a?; if b then else 1 end; end
def a?; while b do 1 end; end
def a?; while b do end; end
def a?; until b do end; end
def a?; case b when 1 then 2 end; end
#--- {"config": {"Mode": "aggressive"}}
def a; return true if b; c; end
def a; return b if c; true; end
def a; super || true; end
def a; super; end
def a?; return 1 if b; true; end
def a?; b || 1; end
def a?; b; end
#--- {"config": {"AllowBangMethods": true, "AllowedMethods": ["b"], "AllowedPatterns": ["^c"], "WaywardPredicates": ["d?"]}}
def a!; true; end
def b; true; end
def cc; true; end
def call; true; end
def d; x.d?; end
def e; x.infinite?; end
