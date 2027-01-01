#--- {"config":{"EnforcedStyle":"semantic"}}
begin
  é; raise a
  begin
    raise b
  rescue
    fail c
    raise
  end
rescue A, raise
  Kernel.fail
  ::Kernel.raise
  Foo.fail
rescue B
  a { fail }
  (raise rescue fail)
else
  raise
  fail
ensure
  raise
end
fail
#--- {"why":"Its own `fail`."}
fail
def self.fail; end
#---
é { fail "é" }
a.fail
Kernel.fail
A::Kernel.fail
def a; fail; end
#--- {"config":{"EnforcedStyle":"only_fail"}}
raise a
def raise; end
a&.raise
#--- {"config":{"EnforcedStyle":"semantic"},"why":"With `&.`."}
begin
  a
rescue
  Kernel&.fail
  ::Kernel&.raise
end
