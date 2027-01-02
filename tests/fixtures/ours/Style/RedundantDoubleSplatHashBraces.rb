#--- {"source": "a(**{b: 1})"}
#--- {"source": "a(**{ b: 1, })"}
#--- {"source": "a(**{b: 1, **c})"}
#--- {"source": "a(**{**c, b: 1})"}
#--- {"source": "a(**{b: 1}.merge(c))"}
#--- {"source": "a(**{b: 1}.merge(c: 2))"}
#--- {"source": "a(**{b: 1}.merge({c: 2}))"}
#--- {"source": "a(**{b: 1}.merge({c: 2, **d}))"}
#--- {"source": "a(**{b: 1}.merge({}))"}
#--- {"source": "a(**{b: 1}.merge)"}
#--- {"source": "a(**{b: 1}.merge(c).merge!(d, e))"}
#--- {"source": "a(**{b: 1}&.merge(c))"}
#--- {"source": "a(**{b: 1}.merge(c).d)"}
#--- {"source": "a(**{b: 1}.d.merge(c))"}
#--- {"source": "a(**b.merge({c: 1}))"}
#--- {"source": "a(**merge({c: 1}))"}
#--- {"source": "a(**{b: 1}.merge(c.merge({d: 2})))"}
#--- {"source": "a(**{b: 1}.merge(c) { })"}
#--- {"source": "a(**{'b' => 1})"}
#--- {"source": "a(**{'b': 1})"}
#--- {"source": "a(**{b: 1, 'c' => 1})"}
#--- {"source": "a(**{b: {c: 1}})"}
#--- {"source": "a(**{b: d.merge({c: 1})})"}
#--- {"source": "{**{b: 1}}"}
#--- {"source": "{**{b: {c: 1}.merge(d)}}"}
#--- {"source": "a(**(b ? {c: 1} : {}))"}
#--- {"source": "a(**{b: 1}\n  .merge(c)\n)"}
#--- {"source": "a(** {b: 1})"}
#--- {"source": "a(**{b: 1}::merge(c))"}
#--- {"source": "a(**{})"}
#--- {"source": "a[**{b: 1}]"}
#--- {"source": "super(**{b: 1})"}
#--- {"source": "a(**{**{b: 1}})"}
#--- {"source": "a(**{**{b: 1}}.merge({c: 2}))"}
#--- {"source": "a(**{b: 1}.merge(**{c: 1}))"}
#--- {"source": "a(**{b: 1}.merge(**c, d: 2))"}
#--- {"source": "a(**{b:})"}
#--- {"source": "a(**{b: 1}[{c: 1}])"}
#--- {"source": "a(**{\na: {b:}&.merge(),\na => a.merge()\n})\n"}
#--- {"source": "a(**unless b(**a&.merge())\n{b:}.merge()\nend)\n"}
#--- {"source": "a(**a ? {b:}.merge() : a(**a&.merge()))\n"}
