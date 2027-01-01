#---
# An `and` or `or` takes part as `&&` and `||` do.
ready? (a and b)
ready? a && b
ready? a || b
object.ready? 1, a && b
object&.ready? a || b
#---
# Only a predicate, without parentheses, whose last argument it is.
ready a && b
ready?(a && b)
ready? a && b, 1
ready? (a && b).c
ready? [a && b]
ready? !(a && b)
ready?
ready? a
ready? a && b do |c| c end
ready? a && b, &block
#---
# A ternary that is the first argument.
foo a && b ? c : d
foo a || b ? c : d
object.foo a && b ? c : d, 1
object&.foo a && b ? c : d
object.foo? a && b ? c : d
#---
# Ternaries that are fine.
foo a ? b && c : d
foo(a && b ? c : d)
foo 1, a && b ? c : d
foo 1, 2, (a && b ? c : d)
object.foo = a && b ? c : d
object[a && b ? c : d]
object[1] = a && b ? c : d
foo !a ? c : d
foo? a ? b : c, d && e
foo? 1, a && b ? c : d
#---
# Operators and other forms.
a == (b && c)
a + (b && c ? d : e)
super a && b
foo? (a && b), c
ready? (if a && b then c end)
foo (if a && b then c else d end)
foo (c unless a && b)
