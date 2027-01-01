#---
é = é.concat(1)
@a = @a.map! { |b| b }
$a = $a&.push
@@a = @@a.sort!
a = b.concat(1)
a = @a.concat(1)
a = a.map { 1 }
a.b = a.b.concat(1)
a&.b = a&.b&.push(1)
a&.b = a.b.push(1)
a.b = a.b.map! { 1 }
a.b = a.b(1).push(1)
a.b = a.c.push(1)
a[0] = a[0].push(1)
a[] = a[].push(1)
a.b = a.b.push(1), 2
self.b = b.push(1)
#--- {"why":"What can't be removed."}
a = # é
  a.concat(1)
a =
  a.concat(1)
a("é").b =
  a("é").b.push(1)
a("#{1}").b =
  a("#{1}").b.push(1)
a(%w[1]).b =
  a(%w[1]).b.push(1)
a(/1/).b =
  a(/1/).b.push(1)
a(:"1").b =
  a(:"1").b.push(1)
a(%(1)).b =
  a(%(1)).b.push(1)
a(b << 1).c = a(b << 1).c.push(1)
a("#{1}").b = a("#{1}").b.push(1)
#--- {"why":"Another variable, or a method with its name."}
é = b = 1
é = b.concat(1)
é = é().concat(1)
a.b = a.b { 1 }.push(1)
