#---
binding.irb
binding.pry
debugger
byebug
Kernel.binding.irb
::Kernel.debugger
Pry.rescue { a }
binding.foo
foo.binding.irb
foo.debugger
binding.irb(1)
debugger(1)
self.debugger
page.save_page
page.foo.save_page
foo.binding&.pry
binding&.pry
Foo::Kernel.debugger
#---
require "debug/open"
require "debug/start"
require "debug"
require "debug/open", 1
require debug
foo.require "debug/open"
load "debug/open"
#---
# Used for something else: another method of the same name.
foo(pry)
foo(debugger)
foo.bar(byebug)
[pry]
foo([pry])
foo(a: pry)
{ a: pry }
pry.foo
pry + 1
pry(1).foo
foo(pry(1))
foo = pry
foo { pry }
foo.bar { pry }
foo.bar { baz(pry) }
foo.bar { a = pry }
foo.bar { [pry] }
foo.bar { pry; 1 }
foo.bar(begin; pry; end)
foo.bar((pry))
foo.bar(pry ? 1 : 2)
foo.bar(-> { pry })
#--- {"config": {"DebuggerMethods": ["foo", "a.b", "A::B.c"], "DebuggerRequires": ["d", "e/f"]}}
foo
bar
a.b
c.a.b
a.b.c
A::B.c
B.c
debugger
require "d"
require "e/f"
require "debug/open"
#--- {"config": {"DebuggerMethods": {"A": ["foo"], "B": "bar", "C": null}, "DebuggerRequires": []}}
foo
bar
require "debug/open"
