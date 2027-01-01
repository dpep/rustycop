#---
foo = 1
bar +1
bar -1
bar *foo
bar **foo
bar &foo
bar -foo
bar.baz *foo
bar.baz -1, 2
bar&.baz *foo
bar -1.abs
bar -1 + 2
#---
bar(-1)
bar - 1
bar * foo
bar 1, *foo
bar(*foo)
bar(**foo)
super *foo
super -1
def a(...)
  yield *foo
  yield -1
  yield **foo
end
bar.baz = *foo
#---
a *b do
  c
end
a *b, **c
a *b, &c
a x: -1
a [*b]
a -1 do c end
#---
# `super` is no call like the others.
super &foo
super **foo
