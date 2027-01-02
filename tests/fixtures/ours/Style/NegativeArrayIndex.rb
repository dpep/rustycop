#--- {"source": "a[a.length - 1]"}
#--- {"source": "a[a.size - 2]"}
#--- {"source": "a[a.count - 3]"}
#--- {"source": "a[a.count(1) - 3]"}
#--- {"source": "a[a.length - 0]"}
#--- {"source": "a[a.length - b]"}
#--- {"source": "a[a.length - 1, 2]"}
#--- {"source": "a[a.length + 1]"}
#--- {"source": "a[(a.length - 1)]"}
#--- {"source": "a[b.length - 1]"}
#--- {"source": "a&.[](a.length - 1)"}
#--- {"source": "a.[](a.length - 1)"}
#--- {"source": "a[a&.length - 1]"}
#--- {"source": "self[length - 1]"}
#--- {"source": "self[self.length - 1]"}
#--- {"source": "a[length - 1]"}
#--- {"source": "a.sort[a.length - 1]"}
#--- {"source": "a.sort[a.sort.length - 1]"}
#--- {"source": "a[a.sort.length - 1]"}
#--- {"source": "a.sort.reverse[a.reverse.length - 1]"}
#--- {"source": "a.b[a.b.length - 1]"}
#--- {"source": "a.b.sort[a.b.length - 1]"}
#--- {"source": "a.map { }[a.length - 1]"}
#--- {"source": "@a[@a.length - 1]"}
#--- {"source": "A[A.size - 1]"}
#--- {"source": "A::B[A::B.size - 1]"}
#--- {"source": "[1][[1].length - 1]"}
#--- {"source": "a[a.length - 1_0]"}
#--- {"source": "a[a.length - 0x1f]"}
#--- {"source": "a[a.length - 1.0]"}
#--- {"source": "a[a.length - -1]"}
#--- {"source": "a[a.length-1]"}
#--- {"source": "a[ a.length - 1 ]"}
#--- {"source": "a[a.length - 1] = 2"}
#--- {"source": "a[a.length - 1] += 2"}
#--- {"source": "a[a.length.-(1)]"}
#--- {"source": "a[a.length.-(1, 2)]"}
#--- {"source": "a[a.length - 1 - 1]"}
#--- {"source": "a[b..a.length - 1]"}
#--- {"source": "a[b..(a.length - 1)]"}
#--- {"source": "a[b...a.length - 1]"}
#--- {"source": "a[(b..a.length - 1)]"}
#--- {"source": "a[(b..(a.length - 1))]"}
#--- {"source": "a[0..a.length - 1]"}
#--- {"source": "a[..a.length - 1]"}
#--- {"source": "a[1..]"}
#--- {"source": "a[b.c..a.length - 1]"}
#--- {"source": "a[b.sort..a.length - 1]"}
#--- {"source": "a[b..c.length - 1]"}
#--- {"source": "a.b[c..a.b.length - 1]"}
#--- {"source": "a.sort[c..a.sort.length - 1]"}
#--- {"source": "a.sort[c..a.length - 1]"}
#--- {"source": "a[b..a.length - 0]"}
#--- {"source": "a[b..[a.length - 1]]"}
#--- {"source": "a[b..(a.length - 1; c)]"}
#--- {"source": "a[()]"}
#--- {"source": "a[(b; a.length - 1)]"}
#--- {"source": "a[[a.length - 1]]"}
#--- {"source": "a[*b]"}
#--- {"source": "a[b: 1]"}
#--- {"source": "a[b..a.length - 1, 1]"}
#--- {"source": "a[(a.length - 1)..b]"}
#--- {"source": "a[a[a.length - 1].length - 1]"}
#--- {"source": "a.sort { }[a.length - 1]"}
#--- {"source": "a.sort { }[a.sort { }.length - 1]"}
#--- {"source": "a\n  .b[a.length - 1]"}
#--- {"source": "é[é.length - 1]"}
#--- {"source": "a.rotate(1)[a.length - 1]"}
#--- {"source": "a.shuffle.sort[a.rotate.length - 1]"}
#--- {"source": "super[a.length - 1]"}
#--- {"source": "a[b..!a]"}
#--- {"source": "a[defined?(a.length - 1)..b]"}
#--- {"source": "a[b..defined?(a.length - 1)]"}
