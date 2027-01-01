#---
a ; b
a { ; b }
( ; b)
"#{ ; b}"
f <<~A ; c
  b ; c
A
def a ; end
 ;
#--- {"others":{"Layout/SpaceInsideParens":{"Enabled":true,"EnforcedStyle":"space"}}}
( ; b)
a { ; b }
#--- {"others":{"Layout/SpaceInsideParens":{"Enabled":true,"EnforcedStyle":"compact"},"Layout/SpaceInsideBlockBraces":{"Enabled":true,"EnforcedStyle":"no_space"}}}
( ; b)
a { ; b }
#--- {"others":{"Layout/SpaceInsideParens":{"Enabled":false,"EnforcedStyle":"space"},"Layout/SpaceInsideBlockBraces":{"Enabled":true,"EnforcedStyle":"space"}}}
( ; b)
a { ; b }
#--- {"others":{"Layout/SpaceInsideParens":{"Enabled":true,"EnforcedStyle":"no_space"}}}
( ; b)
#---
"\
#{ ;}"
/a\
/ ;b
