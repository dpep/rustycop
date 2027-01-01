#---
é = { é: 'ü', }
é = { é: 1, **b, } # é
é(é: 1, b: 2,)
é(1, { é: 1, })
é = {
  é: <<~A,
    ü,
  A
}
#--- {"config":{"EnforcedStyleForMultiline":"comma"}}
é = {
  é: 1,
  ü: 'é'
}
é = {
  é: 1, ü: 'é'
}
é = { é: 1,
      ü: 'é', }
é = {
  é: [
    'é'
  ]
}
é = {
  é: <<~A
    ü
  A
}
#--- {"config":{"EnforcedStyleForMultiline":"consistent_comma"}}
é = { é: 1,
      ü: 'é' }
é = {
  é: 1, ü: 'é' # é,
}
é = { é: [
  1
] }
#--- {"config":{"EnforcedStyleForMultiline":"diff_comma"}}
é = { é: 1,
      ü: 'é' }
é = {
  é: 1, ü: 'é' # é,
}
é = { é: 1,
      ü: 'é', }
