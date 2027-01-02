#--- {"source": "attr :a\nattr :a, true\nattr :a, false\nattr 'a', :b\nattr\nfoo.attr :a\nself.attr :a\nattr(:a, true) # b\n"}
#--- {"source": "class A\n  attr :a\n  def attr(a); end\n  attr :b\nend\nClass.new { attr :a }\n"}
