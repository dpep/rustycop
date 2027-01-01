def supers(a, b = 1, *c, d:, &e)
  f = 1
  a = 2
  foo { |g| super }
  a = 3
  super()
end

def bindings(a)
  b = 1
  foo { |c| binding }
  b = 2
  c = 3
  binding(c)
  d = 4
  foo.binding(nil)
  foo&.binding
  e = 5
  foo.binding
end

def captures(a)
  /(?<b>.)(?<c>.)(?<C>.)(?<if>.)/ =~ a
  /(?<b>.)(?<b>.)/x =~ (b = a)
  /# (?<d>.)
   (?<e>.) [(?<f>] \(?<g>\)/x =~ a
  /#{a}(?<h>.)/ =~ a
  a =~ /(?<i>.)/
  if /(?<j>.)/ =~ a
    b
  end
end
