#---
a.method(:b).bind(c).call
a.bind(c).call(d, *e, f: 1, &g)
a.bind(c).call { |x| x }
bind(c).call 1
a.bind(c, d).call
a.bind.call
a.bind(c)&.call
a&.bind(c).call
a.bind(c).(1)
a.bind(c)::call(1)
a
  .bind(c)
  .call(
    1
  )
