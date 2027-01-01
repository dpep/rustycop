#---
é( )
a&.b()
É()
Foo()
not()
a.()
def m(a = b(), c: d()) = a
x() { |a| }
y() # a comment
"é #{z()}"
#--- {"why":"Assignments to the same name."}
a = a()
é = b = é()
c, (d, *e), f.g = d(), e(), g()
h ||= h()
i.j ||= j()
k[0] += k()
l = m { l() }
n = o.n()
@p = p()
q = r { s() }
#--- {"why":"It would read as another thing."}
a = 1
b(a() / 2)
c(é() -1)
d() [1]
e(f() ? 1 : 2)
#--- {"ruby":"3.4","why":"The parameter of a block."}
a { it() }
a { |b| it() }
a { || it() }
-> { it() }
-> () { it() }
a { b.it() }
a { it() { 1 } }
it()
#--- {"config":{"AllowedMethods":["a"],"AllowedPatterns":["^é"]}}
a()
é()
b()
#--- {"why":"Each would still be a call without them."}
a.É()
a::É()
a.é()
a.Foo()
a&.Foo()
