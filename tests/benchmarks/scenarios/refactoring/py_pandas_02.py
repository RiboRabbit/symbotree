# QA-1202 refactoring: Pandas-style reduction → native compute

def PandasPipeline_02(rows):
    import pandas as pd
    df = pd.DataFrame({"v": rows})
    return float(df["v"].sum())

def main():
    return PandasPipeline_02([1.0, 2.0, 3.0])
