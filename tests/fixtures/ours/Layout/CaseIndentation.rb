#--- {"source": "case a\n  when b\n  c\nwhen d\nend\nx = case a\n    when b\n  when c; d\nend\ncase a\nwhen b; c; when d\n  e\nend\né = case a; when b\n  c; end\n"}
#--- {"source": "case a\n  in b\n  c\nin d\nend\n"}
#--- {"source": "x = case a\n    when b\nwhen c\nend\ncase a\n when b\n  end\ncase a\n  when b then 1 end\ncase a\n  when b\n  else 1 end\n", "config": {"EnforcedStyle": "end"}}
#--- {"source": "x = case a\n    when b\n      when c\nend\ncase a\nwhen b\n    when c\nend\n", "config": {"IndentOneStep": true}}
#--- {"source": "\tcase a\n\twhen b\n\t\twhen c\nend\n\tx = case a\nwhen b\nend\n", "config": {"IndentOneStep": true}, "others": {"Layout/IndentationStyle": {"EnforcedStyle": "tabs"}}}
