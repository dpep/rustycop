#--- {"config":{"EnforcedStyle":"no_space"}, "others":{"Style/BlockDelimiters":{"EnforcedStyle":"line_count_based"}}, "why":"only the lines of the braces count"}
a
  .b {|é| é }
a {
  é }
é(1) { }
#--- {"config":{"EnforcedStyle":"no_space"}, "others":{"Style/BlockDelimiters":{"EnforcedStyle":"semantic"}}}
é {
  1 }
a \
  { é }
a \
  \
  { é }
é {}
é { _1 }
é { it }
-> { é }
a{ 1 }
#--- {"config":{"EnforcedStyle":"space","EnforcedStyleForEmptyBraces":"no_space"}}
é {}
é{ }
é	{ 1 }
a \
  {}
é{ 1 }
->(a){ a }
#--- {"config":{"EnforcedStyle":"no_space","EnforcedStyleForEmptyBraces":"space"}}
é{}
é {}
#--- {"why":"an empty block tells the style of empty braces only"}
é {}
é {}
#--- {"config":{"EnforcedStyle":"no_space"}}
é do end
é do 1 end
é(1)do 1 end
#---
é(1)do 1 end
