#--- {"why": "The range goes past the end of the file.", "config": {"EnforcedStyleAlignWith": "start_of_line"}, "others": {"Layout/EndAlignment": {"Enabled": true, "EnforcedStyleAlignWith": "keyword"}, "Layout/DefEndAlignment": {"Enabled": true, "EnforcedStyleAlignWith": "start_of_line"}}, "source": "    var = while a\n  b\nend\n"}
#--- {"source":"\ufeff(\na\n)\n","why":"the line starts left of its first column"}
#--- {"source":"\ufeffif a\nb\nend\n"}
