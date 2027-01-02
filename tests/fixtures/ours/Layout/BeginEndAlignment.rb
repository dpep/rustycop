#--- {"source": "x = begin\n  a\n    end\nx << begin\n  a\n     end\nputs 1; begin\n  a\nend\nbegin; a; end\né = b(begin\n  a\n  end)\n\tbegin\n  a\nend while c\n"}
#--- {"source": "x = begin\n  a\nend\nbegin\n end\nx = begin\n  a\n    end\n\tx = begin\n  a\nend\n", "config": {"EnforcedStyleAlignWith": "begin"}}
