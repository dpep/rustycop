#---
aB = 1
@aB = @@aB = $aB = 1
_ = _a = a_b = é = aÉ = 1
def c(aB, bC = 1, *cD, dE:, eF: 1, **fG, &gH)
  aB + bC
end
def d(*, **, &); end
aB += 1
aB, (bC, *cD) = 1
b { |aB; bC| aB }
#--- {"config": {"EnforcedStyle": "camelCase"}}
a_b = aB = _aB = _ab = _ = a = 1
__a = 1
__ = 1
@a_b = 1
#--- {"config": {"AllowedIdentifiers": ["aB"], "AllowedPatterns": ["C$"], "ForbiddenIdentifiers": ["foo", "aB"], "ForbiddenPatterns": ["_at$"]}}
aB = @aB = bC = bD = 1
foo = @foo = $foo = 1
x_at = $x_at = 1
$bD = 1
foo
