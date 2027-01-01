#---
é { | ü, (  a,  (  b,  *c)),  *d | 1 }
é { |ü|1 }
é { |ü ; é, b | 1 }
é { |ü , | 1 }
é { |ü,| 1 }
é { |
  ü,
    b
  | 1 }
é { |ü,  b = 'é, é',  &c| 1 }
é do | ü |
end
->(  ü  ) { 1 }
->(ü){1}
-> ü,  b { 1 }
é { || 1 }
é { _1 }
é { |	ü| ü }
#--- {"config":{"EnforcedStyleInsidePipes":"space"}}
é { |ü| 1 }
é { |  ü  | 1 }
é { | ü, | 1 }
é { | ü,| 1 }
é { | ü,  | 1 }
é { |ü; b| 1 }
é { | (ü, é) | 1 }
é { |(ü, é)| 1 }
é { |
  ü
  | 1 }
->(ü) { 1 }
->( ü ) { 1 }
#--- {"config":{"EnforcedStyleInsidePipes":"space"}, "others":{"Layout/SpaceInsideParens":{"Enabled":false}}}
->(ü) { 1 }
->(  ü  ) { 1 }
#--- {"others":{"Layout/SpaceInsideParens":{"Enabled":true}}}
->(  ü,  é  ) { 1 }
