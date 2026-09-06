# Case dispatch.
def label(status)
  case status
  when 200 then "ok"
  else "error"
  end
end
