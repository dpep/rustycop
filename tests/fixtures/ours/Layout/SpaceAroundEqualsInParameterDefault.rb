#--- {"config":{"EnforcedStyle":"no_space"}}
def f(y\
=begin
=end
= 0)
end
#---
def f(y\
=begin
=end
= 0, z=1)
end
#---
def f(y= # a = b
 0)
end
