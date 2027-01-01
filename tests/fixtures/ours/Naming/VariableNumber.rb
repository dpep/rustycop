#---
a1 = 1
a_1 = 1
@a_1 = @@a_1 = 1
$a_1 = 1
_1a = 1
a_1b = 1
a__1 = 1
def b_1(c_1, d_1 = 1, *e_1, f_1:, &g_1); end
def self.b_2; end
b { |c_1, (d_1, e_1)| c_1 }
[:a_1, :a1, :"", :"a b_1", :"1", a_1: 1]
%i[a_1]
a_1 += 1
a_1, b1 = 1, 2
x86_64 = :x86_64
@x86_64 = 1
:iso8601
#--- {"config": {"EnforcedStyle": "snake_case"}}
a1 = a_1 = a = 1
def b1; end
:c1
x86 = iso8601 = 1
:_1
#--- {"config": {"EnforcedStyle": "non_integer"}}
a1 = a_1 = a = 1
def b1; end
:c_1
[:_1, :"1"]
#--- {"config": {"CheckMethodNames": false, "CheckSymbols": false}}
def a_1; end
:a_1
b_1 = 1
#--- {"config": {"AllowedIdentifiers": ["a_1"], "AllowedPatterns": ["^b"]}}
a_1 = @a_1 = b_1 = @b_1 = 1
def a_1; end
:b_2
:a_2
