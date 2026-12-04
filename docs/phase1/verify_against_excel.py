import sys, openpyxl
sys.path.insert(0,__import__('os').path.dirname(__file__))
import reference_engine as R
sd,days,emps,rows=R.generate(sys.argv[1])
wv=openpyxl.load_workbook(sys.argv[1],data_only=True)
ws=wv['KPI target nhân viên ngày']; so=wv['So do']
cols=[m[0] for m in R.METRICS]
maxerr=0;bad=0
for i,row in enumerate(rows):
  r=8+i
  assert ws[f'D{r}'].value==row['employee_code'] and ws[f'A{r}'].value==row['target_date'],(r,)
  for j,c in enumerate(cols):
    x=ws.cell(r,8+j).value; y=row[c]
    e=abs(x-y)/max(1,abs(x)); maxerr=max(maxerr,e)
    if e>1e-12: bad+=1; print('MISMATCH',r,c,x,y)
print('rows',len(rows),'cells',len(rows)*len(cols),'bad',bad,'max rel err',maxerr)
# So do checks
for a in sd['alloc']:
  r=[rr for rr in range(2,15) if so[f'J{rr}'].value==a['code']][0]
  assert abs(so[f'L{r}'].value-a['dt_pct'])<1e-15 and abs(so[f'M{r}'].value-a['bill_pct'])<1e-15,a
for n in sd['tree']:
  for col in 'DEFG':
    if col in n:
      x=so[f'{col}{n["row"]}'].value; assert abs(x-n[col])/max(1,abs(x))<1e-12,(n,col,x)
for s in sd['shifts'].values():
  r=s['row']
  for col in 'DEFG':
    key='tbb' if col=='G' else col
    x=so[f'{col}{r}'].value; assert abs(x-s[key])/max(1,abs(x))<1e-12,(r,col,x,s[key])
print('So do OK: B1',so['B1'].value,'C2',so['C2'].value)
