#---
é = ['é', 'ü', ]
é = %w[é, ü,]
é, = 1, 2
é[1,]
é = [
  <<~A,
    ü,
  A
]
#--- {"config":{"EnforcedStyleForMultiline":"comma"}}
é = [
  'é',
  'ü'
]
é = [
  'é', 'ü',
]
é = %w[
  a
  b
]
é = [
  <<~A.b
    ü
  A
]
é = [
  a: 1
]
#--- {"config":{"EnforcedStyleForMultiline":"consistent_comma"}}
é = ['é',
     'ü']
é = [
  'é', 'ü' # é,
]
é = [a {
  1
}]
#--- {"config":{"EnforcedStyleForMultiline":"diff_comma"}}
é = ['é',
     'ü']
é = [
  'é', 'ü' # é,
]
é = ['é',
     'ü',]
